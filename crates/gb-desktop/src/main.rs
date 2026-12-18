mod audio;
mod input;
mod overlay;
mod palette;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::Parser;
use gb_core::{Cartridge, GameBoy, SCREEN_HEIGHT, SCREEN_WIDTH};
use minifb::{Scale, Window, WindowOptions};

use audio::AudioOutput;
use input::{Action, KeybindConfig, KeyboardLayout, LayoutChoice};
use overlay::KeybindMenu;
use palette::Palette;

const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706); // ~59.7275 Hz

#[derive(Parser, Debug)]
#[command(name = "gb-desktop", about = "Game Boy (DMG-01) Emulator")]
struct Args {
    /// Path to a .gb ROM file (optional with --configure-keys or --print-keys)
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
    #[arg(long, default_value = "keybinds.toml")]
    keybinds: PathBuf,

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

fn save_battery_ram(gb: &GameBoy, sav_path: &Path) {
    if let Some(ram) = gb.bus.cartridge.save_ram() {
        if let Err(e) = std::fs::write(sav_path, ram) {
            eprintln!("Warning: failed to write {}: {e}", sav_path.display());
        }
    }
}

fn load_keybinds(args: &Args) -> Result<KeybindConfig, String> {
    let explicit_layout = match args.layout {
        LayoutChoice::Auto => None,
        other => Some(other.resolve()),
    };

    let mut should_save = false;
    let mut cfg = if args.keybinds.exists() {
        let content = std::fs::read_to_string(&args.keybinds)
            .map_err(|e| format!("Failed to read {}: {e}", args.keybinds.display()))?;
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
        save_keybinds(&args.keybinds, &cfg);
    }

    Ok(cfg)
}

fn save_keybinds(path: &Path, cfg: &KeybindConfig) {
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
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse();
    let mut keybinds = load_keybinds(&args)?;

    if args.print_keys {
        print!("{}", keybinds.to_toml());
        if args.rom.is_none() && !args.configure_keys {
            return Ok(());
        }
    }

    let Some(rom_path) = args.rom.as_ref() else {
        if args.configure_keys {
            return run_standalone_configurator(&args, &mut keybinds);
        }
        return Err("Missing <ROM> path (or pass --configure-keys / --print-keys)".to_string());
    };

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

    let boot_rom = load_boot_rom(args.boot_rom.as_deref())?;
    let mut gb = GameBoy::new(cart, boot_rom);

    let mut audio = if args.mute {
        None
    } else {
        AudioOutput::try_new()
    };
    if let Some(a) = &audio {
        gb.set_sample_rate(a.sample_rate);
    }

    println!("{}", keybinds.summary_banner());

    let title = if gb.bus.cartridge.title.is_empty() {
        "Game Boy (DMG-01)".to_string()
    } else {
        format!("Game Boy - {}", gb.bus.cartridge.title)
    };

    let mut window = Window::new(
        &title,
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
    let mut menu_shades = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT];
    let mut menu = args.configure_keys.then(KeybindMenu::new);

    while window.is_open() {
        let frame_start = Instant::now();

        if let Some(active_menu) = menu.as_mut() {
            if active_menu.update(&window, &mut keybinds) {
                active_menu.render(&keybinds, &mut menu_shades);
                blit_shades(&menu_shades, palette.colors(), &mut rgb_buf);
                window
                    .update_with_buffer(&rgb_buf, SCREEN_WIDTH, SCREEN_HEIGHT)
                    .map_err(|e| format!("Window update failed: {e}"))?;
                std::thread::sleep(FRAME_DURATION);
                continue;
            }
            if active_menu.dirty {
                save_keybinds(&args.keybinds, &keybinds);
                println!("Saved keybinds to {}", args.keybinds.display());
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
        if keybinds.is_pressed(&window, Action::Palette) {
            palette = palette.next();
        }
        if keybinds.is_pressed(&window, Action::Mute) {
            muted = !muted;
        }
        if keybinds.is_pressed(&window, Action::QuickSave) {
            if let Ok(bytes) = bincode::serialize(&gb) {
                let _ = std::fs::write(&state_path, bytes);
            }
        }
        if keybinds.is_pressed(&window, Action::QuickLoad) {
            if let Ok(bytes) = std::fs::read(&state_path) {
                if let Ok(loaded) = bincode::deserialize::<GameBoy>(&bytes) {
                    gb = loaded;
                    if let Some(a) = &audio {
                        gb.set_sample_rate(a.sample_rate);
                    }
                }
            }
        }

        for &action in &Action::ALL[..8] {
            if let Some(btn) = action.gb_button() {
                gb.set_button(btn, keybinds.is_down(&window, action));
            }
        }

        let turbo = keybinds.is_down(&window, Action::Turbo);
        let frames_this_tick = if turbo { 4 } else { 1 };

        for _ in 0..frames_this_tick {
            if args.doctor {
                let mut t = 0u32;
                while t < gb_core::gameboy::T_CYCLES_PER_FRAME {
                    println!("{}", gb.cpu.doctor_line(&gb.bus));
                    t += (gb.step() as u32) * 4;
                }
            } else {
                gb.run_frame();
            }

            let samples = gb.drain_audio_samples();
            if let Some(a) = &mut audio {
                if !muted && !turbo {
                    a.push_samples(&samples);
                }
            }
        }

        blit_shades(gb.framebuffer(), palette.colors(), &mut rgb_buf);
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

    save_battery_ram(&gb, &sav_path);
    Ok(())
}

fn run_standalone_configurator(args: &Args, keybinds: &mut KeybindConfig) -> Result<(), String> {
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

    if menu.dirty || !args.keybinds.exists() {
        save_keybinds(&args.keybinds, keybinds);
        println!("Saved keybinds to {}", args.keybinds.display());
    }
    Ok(())
}
