#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod dialog;
mod input;
mod overlay;
mod palette;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::Parser;
use gb_core::{Cartridge, GameBoy, SCREEN_HEIGHT, SCREEN_WIDTH};
use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};

use audio::AudioOutput;
use input::{Action, KeybindConfig, KeyboardLayout, LayoutChoice};
use overlay::KeybindMenu;
use palette::Palette;

const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706); // ~59.7275 Hz

#[derive(Parser, Debug)]
#[command(name = "gb-desktop", about = "Game Boy (DMG-01) Emulator")]
struct Args {
    /// Path to a .gb ROM file (optional; opens Home Launcher if omitted)
    rom: Option<PathBuf>,

    /// Window integer scale factor (1..8)
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u8).range(1..=8))]
    scale: u8,

    /// Initial DMG color palette
    #[arg(long, value_enum, default_value_t = Palette::Classic)]
    palette: Palette,

    /// Keyboard layout preset (auto detects OS layout: azerty, qwerty, qwertz)
    #[arg(long, value_enum, default_value_t = LayoutChoice::Auto)]
    layout: LayoutChoice,

    /// Path to persistent keybindings TOML file
    #[arg(long)]
    keybinds: Option<PathBuf>,

    /// Override a keybinding (repeatable, e.g. --bind up=Z,Up --bind b=W)
    #[arg(long = "bind", value_name = "ACTION=KEYS")]
    bind: Vec<String>,

    /// Open the interactive keybind configurator on startup
    #[arg(long)]
    configure_keys: bool,

    /// Print the resolved keybindings (TOML) to stdout
    #[arg(long)]
    print_keys: bool,

    /// Optional 256-byte DMG boot ROM
    #[arg(long)]
    boot_rom: Option<PathBuf>,

    /// Start with audio muted
    #[arg(long)]
    mute: bool,

    /// Print Game Boy Doctor CPU trace lines to stdout
    #[arg(long)]
    doctor: bool,
}

struct LoadedGame {
    gb: GameBoy,
    sav_path: PathBuf,
    state_path: PathBuf,
    title: String,
}

fn to_minifb_scale(scale: u8) -> Scale {
    match scale {
        1 => Scale::X1,
        2 => Scale::X2,
        4 => Scale::X4,
        8 => Scale::X8,
        _ => Scale::X4,
    }
}

fn load_boot_rom(path: Option<&Path>) -> Result<Option<[u8; 256]>, String> {
    let Some(p) = path else {
        return Ok(None);
    };
    let bytes = std::fs::read(p).map_err(|e| format!("Failed to read boot ROM: {e}"))?;
    let arr: [u8; 256] = bytes
        .try_into()
        .map_err(|_| "Boot ROM must be exactly 256 bytes".to_string())?;
    Ok(Some(arr))
}

fn load_game(
    rom_path: &Path,
    boot_rom: Option<[u8; 256]>,
    sample_rate: Option<u32>,
) -> Result<LoadedGame, String> {
    let rom_bytes = std::fs::read(rom_path)
        .map_err(|e| format!("Failed to read ROM {}: {e}", rom_path.display()))?;
    let mut cart = Cartridge::from_bytes(rom_bytes)?;

    let sav_path = rom_path.with_extension("sav");
    let state_path = rom_path.with_extension("state");
    if cart.has_battery && sav_path.exists() {
        if let Ok(data) = std::fs::read(&sav_path) {
            cart.load_save_ram(&data);
        }
    }

    let title = if cart.title.is_empty() {
        "Game Boy (DMG-01)".to_string()
    } else {
        format!("Game Boy - {}", cart.title)
    };

    let mut gb = GameBoy::new(cart, boot_rom);
    if let Some(rate) = sample_rate {
        gb.set_sample_rate(rate);
    }

    Ok(LoadedGame {
        gb,
        sav_path,
        state_path,
        title,
    })
}

fn save_battery_ram(gb: &GameBoy, sav_path: &Path) {
    if let Some(ram) = gb.bus.cartridge.save_ram() {
        if let Err(e) = std::fs::write(sav_path, ram) {
            eprintln!("Warning: failed to write {}: {e}", sav_path.display());
        }
    }
}

fn resolve_keybinds_path(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if Path::new("keybinds.toml").exists() {
        return PathBuf::from("keybinds.toml");
    }

    #[cfg(target_os = "macos")]
    {
        let in_app_bundle = std::env::current_exe()
            .ok()
            .is_some_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"));
        let cwd_is_root = std::env::current_dir()
            .ok()
            .is_some_and(|p| p == Path::new("/"));
        if in_app_bundle || cwd_is_root {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join("Library/Application Support/GameBoyEmulator/keybinds.toml");
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let portable = dir.join("keybinds.toml");
                if portable.exists() {
                    return portable;
                }
            }
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata)
                .join("GameBoyEmulator")
                .join("keybinds.toml");
        }
    }

    PathBuf::from("keybinds.toml")
}

fn load_keybinds(args: &Args, keybinds_path: &Path) -> Result<KeybindConfig, String> {
    let explicit_layout = match args.layout {
        LayoutChoice::Auto => None,
        other => Some(other.resolve()),
    };

    let mut should_save = false;
    let mut cfg = if keybinds_path.exists() {
        let content = std::fs::read_to_string(keybinds_path)
            .map_err(|e| format!("Failed to read {}: {e}", keybinds_path.display()))?;
        let loaded = KeybindConfig::from_toml(&content)?;
        if let Some(wanted) = explicit_layout {
            if wanted != loaded.layout {
                should_save = true;
                KeybindConfig::preset(wanted)
            } else {
                loaded
            }
        } else {
            loaded
        }
    } else {
        let layout = explicit_layout.unwrap_or_else(KeyboardLayout::detect_system);
        if explicit_layout.is_some() || !args.bind.is_empty() {
            should_save = true;
        }
        KeybindConfig::preset(layout)
    };

    for spec in &args.bind {
        cfg.apply_cli_bind(spec)?;
        should_save = true;
    }

    if should_save {
        save_keybinds(keybinds_path, &cfg);
    }

    Ok(cfg)
}

fn save_keybinds(path: &Path, cfg: &KeybindConfig) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if let Err(e) = std::fs::write(path, cfg.to_toml()) {
        eprintln!("Warning: failed to save {}: {e}", path.display());
    }
}

fn blit_shades(shades: &[u8], colors: [u32; 4], rgb_buf: &mut [u32]) {
    for (dst, &shade) in rgb_buf.iter_mut().zip(shades.iter()) {
        *dst = colors[(shade & 0x03) as usize];
    }
}

fn main() {
    #[cfg(all(windows, not(debug_assertions)))]
    unsafe {
        let _ = winapi::um::wincon::AttachConsole(winapi::um::wincon::ATTACH_PARENT_PROCESS);
    }

    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let filtered_args: Vec<std::ffi::OsString> = std::env::args_os()
        .filter(|a| !a.to_string_lossy().starts_with("-psn_"))
        .collect();
    let args = Args::parse_from(filtered_args);

    let keybinds_path = resolve_keybinds_path(args.keybinds.as_deref());
    let mut keybinds = load_keybinds(&args, &keybinds_path)?;

    if args.print_keys {
        print!("{}", keybinds.to_toml());
        if args.rom.is_none() && !args.configure_keys {
            return Ok(());
        }
    }

    if args.rom.is_none() && args.configure_keys {
        return run_standalone_configurator(&args, &keybinds_path, &mut keybinds);
    }

    let boot_rom = load_boot_rom(args.boot_rom.as_deref())?;
    let mut audio = if args.mute {
        None
    } else {
        AudioOutput::try_new()
    };
    let sample_rate = audio.as_ref().map(|a| a.sample_rate);

    let mut active_game = match args.rom.as_deref() {
        Some(rom_path) => Some(load_game(rom_path, boot_rom, sample_rate)?),
        None => None,
    };

    println!("{}", keybinds.summary_banner());

    let initial_title = active_game
        .as_ref()
        .map_or_else(|| "Game Boy (DMG-01)".to_string(), |g| g.title.clone());

    let mut window = Window::new(
        &initial_title,
        SCREEN_WIDTH,
        SCREEN_HEIGHT,
        WindowOptions {
            scale: to_minifb_scale(args.scale),
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("Failed to open window: {e}"))?;
    window.set_target_fps(0);

    let mut palette = args.palette;
    let mut muted = args.mute;
    let mut rgb_buf = vec![0u32; SCREEN_WIDTH * SCREEN_HEIGHT];
    let mut overlay_shades = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT];
    let mut menu: Option<KeybindMenu> = None;
    let mut launcher_status: Option<String> = None;

    while window.is_open() {
        let frame_start = Instant::now();

        if let Some(active_menu) = menu.as_mut() {
            if active_menu.update(&window, &mut keybinds) {
                active_menu.render(&keybinds, &mut overlay_shades);
                blit_shades(&overlay_shades, palette.colors(), &mut rgb_buf);
                window
                    .update_with_buffer(&rgb_buf, SCREEN_WIDTH, SCREEN_HEIGHT)
                    .map_err(|e| format!("Window update failed: {e}"))?;
                std::thread::sleep(FRAME_DURATION);
                continue;
            }
            if active_menu.dirty {
                save_keybinds(&keybinds_path, &keybinds);
                println!("Saved keybinds to {}", keybinds_path.display());
            }
            menu = None;
            continue;
        }

        if keybinds.is_down(&window, Action::Quit) {
            break;
        }
        if keybinds.is_pressed(&window, Action::Configure) {
            menu = Some(KeybindMenu::new());
            continue;
        }

        let cmd_or_ctrl = window.is_key_down(Key::LeftSuper)
            || window.is_key_down(Key::RightSuper)
            || window.is_key_down(Key::LeftCtrl)
            || window.is_key_down(Key::RightCtrl);
        let open_shortcut = window.is_key_pressed(Key::F2, KeyRepeat::No)
            || (cmd_or_ctrl && window.is_key_pressed(Key::O, KeyRepeat::No));
        let launcher_open = active_game.is_none()
            && (window.is_key_pressed(Key::Enter, KeyRepeat::No)
                || window.is_key_pressed(Key::O, KeyRepeat::No));

        if open_shortcut || launcher_open {
            if let Some(picked_path) = dialog::pick_rom_file() {
                if let Some(prev) = &active_game {
                    save_battery_ram(&prev.gb, &prev.sav_path);
                }
                match load_game(&picked_path, boot_rom, sample_rate) {
                    Ok(new_game) => {
                        window.set_title(&new_game.title);
                        active_game = Some(new_game);
                        launcher_status = None;
                    }
                    Err(err) => {
                        launcher_status = Some("INVALID ROM FILE".to_string());
                        eprintln!("Error loading ROM: {err}");
                    }
                }
            }
            continue;
        }

        if keybinds.is_pressed(&window, Action::Palette) {
            palette = palette.next();
        }
        if keybinds.is_pressed(&window, Action::Mute) {
            muted = !muted;
        }

        let Some(game) = active_game.as_mut() else {
            overlay::render_home_screen(
                keybinds.layout.display_name(),
                muted,
                launcher_status.as_deref(),
                &mut overlay_shades,
            );
            blit_shades(&overlay_shades, palette.colors(), &mut rgb_buf);
            window
                .update_with_buffer(&rgb_buf, SCREEN_WIDTH, SCREEN_HEIGHT)
                .map_err(|e| format!("Window update failed: {e}"))?;
            std::thread::sleep(FRAME_DURATION);
            continue;
        };

        if keybinds.is_pressed(&window, Action::QuickSave) {
            if let Ok(bytes) = bincode::serialize(&game.gb) {
                let _ = std::fs::write(&game.state_path, bytes);
            }
        }
        if keybinds.is_pressed(&window, Action::QuickLoad) {
            if let Ok(bytes) = std::fs::read(&game.state_path) {
                if let Ok(loaded) = bincode::deserialize::<GameBoy>(&bytes) {
                    game.gb = loaded;
                    if let Some(rate) = sample_rate {
                        game.gb.set_sample_rate(rate);
                    }
                }
            }
        }

        for &action in &Action::ALL[..8] {
            if let Some(btn) = action.gb_button() {
                game.gb.set_button(btn, keybinds.is_down(&window, action));
            }
        }

        let turbo = keybinds.is_down(&window, Action::Turbo);
        let frames_this_tick = if turbo { 4 } else { 1 };

        for _ in 0..frames_this_tick {
            if args.doctor {
                let mut t = 0u32;
                while t < gb_core::gameboy::T_CYCLES_PER_FRAME {
                    println!("{}", game.gb.cpu.doctor_line(&game.gb.bus));
                    t += (game.gb.step() as u32) * 4;
                }
            } else {
                game.gb.run_frame();
            }

            let samples = game.gb.drain_audio_samples();
            if let Some(a) = &mut audio {
                if !muted && !turbo {
                    a.push_samples(&samples);
                }
            }
        }

        blit_shades(game.gb.framebuffer(), palette.colors(), &mut rgb_buf);
        window
            .update_with_buffer(&rgb_buf, SCREEN_WIDTH, SCREEN_HEIGHT)
            .map_err(|e| format!("Window update failed: {e}"))?;

        if !turbo {
            if let Some(a) = &audio {
                if !muted && a.queued_len() > (a.sample_rate as usize / 10) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            let elapsed = frame_start.elapsed();
            if elapsed < FRAME_DURATION {
                std::thread::sleep(FRAME_DURATION - elapsed);
            }
        }
    }

    if let Some(game) = &active_game {
        save_battery_ram(&game.gb, &game.sav_path);
    }
    Ok(())
}

fn run_standalone_configurator(
    args: &Args,
    keybinds_path: &Path,
    keybinds: &mut KeybindConfig,
) -> Result<(), String> {
    let mut window = Window::new(
        "Game Boy - Keybind Configurator",
        SCREEN_WIDTH,
        SCREEN_HEIGHT,
        WindowOptions {
            scale: to_minifb_scale(args.scale),
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("Failed to open window: {e}"))?;

    let mut menu = KeybindMenu::new();
    let mut menu_shades = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT];
    let mut rgb_buf = vec![0u32; SCREEN_WIDTH * SCREEN_HEIGHT];
    let colors = args.palette.colors();

    while window.is_open() {
        if !menu.update(&window, keybinds) {
            break;
        }
        menu.render(keybinds, &mut menu_shades);
        blit_shades(&menu_shades, colors, &mut rgb_buf);
        window
            .update_with_buffer(&rgb_buf, SCREEN_WIDTH, SCREEN_HEIGHT)
            .map_err(|e| format!("Window update failed: {e}"))?;
        std::thread::sleep(FRAME_DURATION);
    }

    if menu.dirty || !keybinds_path.exists() {
        save_keybinds(keybinds_path, keybinds);
        println!("Saved keybinds to {}", keybinds_path.display());
    }
    Ok(())
}
