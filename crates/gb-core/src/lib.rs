//! Pure-Rust Nintendo Game Boy (DMG-01) hardware emulation core.

pub mod apu;
pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod gameboy;
pub mod interrupts;
pub mod joypad;
pub mod ppu;
pub mod serial;
pub mod timer;

pub use cartridge::Cartridge;
pub use gameboy::GameBoy;
pub use joypad::Button;
pub use ppu::{SCREEN_HEIGHT, SCREEN_WIDTH};
