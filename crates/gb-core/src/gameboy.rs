use serde::{Deserialize, Serialize};

use crate::bus::Bus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;
use crate::joypad::Button;

pub const T_CYCLES_PER_FRAME: u32 = 70_224;

/// Top-level Nintendo Game Boy (DMG-01) emulator instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameBoy {
    pub cpu: Cpu,
    pub bus: Bus,
}

impl GameBoy {
    pub fn new(cartridge: Cartridge, boot_rom: Option<[u8; 256]>) -> Self {
        let has_boot = boot_rom.is_some();
        Self {
            cpu: Cpu::new(has_boot),
            bus: Bus::new(cartridge, boot_rom),
        }
    }

    pub fn from_rom(rom: Vec<u8>) -> Result<Self, String> {
        let cart = Cartridge::from_bytes(rom)?;
        Ok(Self::new(cart, None))
    }

    /// Executes one CPU instruction and returns the number of M-cycles consumed.
    pub fn step(&mut self) -> u8 {
        self.cpu.step(&mut self.bus)
    }

    /// Runs the emulator for one frame (`70,224` T-cycles).
    pub fn run_frame(&mut self) {
        let mut t_cycles = 0u32;
        while t_cycles < T_CYCLES_PER_FRAME {
            let m = self.cpu.step(&mut self.bus);
            t_cycles += (m as u32) * 4;
        }
    }

    pub fn set_button(&mut self, button: Button, pressed: bool) {
        if let Some(irq) = self.bus.joypad.set_button(button, pressed) {
            self.bus.interrupts.request(irq);
        }
    }

    pub fn framebuffer(&self) -> &[u8] {
        self.bus.ppu.framebuffer()
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.bus.apu.set_sample_rate(sample_rate);
    }

    pub fn drain_audio_samples(&mut self) -> Vec<f32> {
        self.bus.apu.drain_samples()
    }

    pub fn serial_output(&self) -> String {
        self.bus.serial.output_string()
    }
}
