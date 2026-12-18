mod audio;
mod palette;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::Parser;
use gb_core::{Button, Cartridge, GameBoy, SCREEN_HEIGHT, SCREEN_WIDTH};
use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};

use audio::AudioOutput;
use palette::Palette;

const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706); // ~59.7275 Hz

#[derive(Parser, Debug)]
#[command(name = "gb-desktop", about = "Game Boy (DMG-01) Emulator")]
struct Args {
    /// Path to a .gb ROM file
    rom: PathBuf,

    /// Window integer scale factor (1..8)
    #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u8).range(1..=8))]
    scale: u8,

    /// Initial DMG color palette
    #[arg(long, value_enum, default_value_t = Palette::Classic)]
    palette: Palette,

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

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse();

    let rom_bytes = std::fs::read(&args.rom)
        .map_err(|e| format!("Failed to read ROM {}: {e}", args.rom.display()))?;
    let mut cart = Cartridge::from_bytes(rom_bytes)?;

    let sav_path = args.rom.with_extension("sav");
    let state_path = args.rom.with_extension("state");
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

    let key_bindings: &[(Key, Button)] = &[
        (Key::Right, Button::Right),
        (Key::D, Button::Right),
        (Key::Left, Button::Left),
        (Key::A, Button::Left),
        (Key::Up, Button::Up),
        (Key::W, Button::Up),
        (Key::Down, Button::Down),
        (Key::S, Button::Down),
        (Key::X, Button::A),
        (Key::K, Button::A),
        (Key::Z, Button::B),
        (Key::J, Button::B),
        (Key::Enter, Button::Start),
        (Key::RightShift, Button::Select),
        (Key::Backspace, Button::Select),
    ];

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let frame_start = Instant::now();

        if window.is_key_pressed(Key::P, KeyRepeat::No) {
            palette = palette.next();
        }
        if window.is_key_pressed(Key::M, KeyRepeat::No) {
            muted = !muted;
        }
        if window.is_key_pressed(Key::F5, KeyRepeat::No) {
            if let Ok(bytes) = bincode::serialize(&gb) {
                let _ = std::fs::write(&state_path, bytes);
            }
        }
        if window.is_key_pressed(Key::F9, KeyRepeat::No) {
            if let Ok(bytes) = std::fs::read(&state_path) {
                if let Ok(loaded) = bincode::deserialize::<GameBoy>(&bytes) {
                    gb = loaded;
                    if let Some(a) = &audio {
                        gb.set_sample_rate(a.sample_rate);
                    }
                }
            }
        }

        // Update joypad state
        for &btn in &[
            Button::Right,
            Button::Left,
            Button::Up,
            Button::Down,
            Button::A,
            Button::B,
            Button::Select,
            Button::Start,
        ] {
            let pressed = key_bindings
                .iter()
                .any(|&(k, b)| b == btn && window.is_key_down(k));
            gb.set_button(btn, pressed);
        }

        let turbo = window.is_key_down(Key::Space);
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

        let colors = palette.colors();
        for (dst, &shade) in rgb_buf.iter_mut().zip(gb.framebuffer().iter()) {
            *dst = colors[(shade & 0x03) as usize];
        }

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
