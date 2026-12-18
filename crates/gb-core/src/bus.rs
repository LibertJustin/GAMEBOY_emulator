use serde::{Deserialize, Serialize};

use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::interrupts::{Interrupt, InterruptController};
use crate::joypad::Joypad;
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::timer::Timer;

/// 16-bit System Bus connecting the LR35902 CPU to Cartridge, RAM, and I/O devices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bus {
    pub cartridge: Cartridge,
    pub interrupts: InterruptController,
    pub timer: Timer,
    pub serial: Serial,
    pub joypad: Joypad,
    pub ppu: Ppu,
    pub apu: Apu,

    wram: Vec<u8>,
    hram: Vec<u8>,
    io_stub: Vec<u8>,

    /// Optional 256-byte DMG boot ROM overlaid at `0x0000..=0x00FF`.
    boot_rom: Option<Vec<u8>>,
    pub boot_rom_enabled: bool,

    /// Total T-cycles elapsed since reset/boot.
    pub total_t_cycles: u64,
}

impl Bus {
    pub fn new(cartridge: Cartridge, boot_rom: Option<[u8; 256]>) -> Self {
        let boot_enabled = boot_rom.is_some();
        Self {
            cartridge,
            interrupts: InterruptController::new(),
            timer: Timer::new(),
            serial: Serial::new(),
            joypad: Joypad::new(),
            ppu: Ppu::new(boot_enabled),
            apu: Apu::new(),
            wram: vec![0x00; 0x2000],
            hram: vec![0x00; 0x7F],
            io_stub: vec![0xFF; 0x80],
            boot_rom: boot_rom.map(|b| b.to_vec()),
            boot_rom_enabled: boot_enabled,
            total_t_cycles: 0,
        }
    }

    /// Pure, side-effect-free read for debuggers and trace inspection.
    pub fn read_byte(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x00FF if self.boot_rom_enabled => self
                .boot_rom
                .as_ref()
                .map_or_else(|| self.cartridge.read_rom(addr), |b| b[addr as usize]),
            0x0000..=0x7FFF => self.cartridge.read_rom(addr),
            0x8000..=0x9FFF => self.ppu.read_vram(addr),
            0xA000..=0xBFFF => self.cartridge.read_ram(addr),
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize],
            0xE000..=0xFDFF => self.wram[(addr - 0xE000) as usize],
            0xFE00..=0xFE9F => self.ppu.read_oam(addr),
            0xFEA0..=0xFEFF => 0xFF,
            0xFF00 => self.joypad.read(),
            0xFF01..=0xFF02 => self.serial.read(addr),
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => self.interrupts.read_if(),
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => self.ppu.read_reg(addr),
            0xFF03 | 0xFF08..=0xFF0E | 0xFF46 | 0xFF4C..=0xFF7F => {
                self.io_stub[(addr - 0xFF00) as usize]
            }
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            0xFFFF => self.interrupts.ie,
        }
    }

    /// Direct write without ticking hardware clocks.
    pub fn write_byte(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x7FFF => self.cartridge.write_rom(addr, val),
            0x8000..=0x9FFF => self.ppu.write_vram(addr, val),
            0xA000..=0xBFFF => self.cartridge.write_ram(addr, val),
            0xC000..=0xDFFF => self.wram[(addr - 0xC000) as usize] = val,
            0xE000..=0xFDFF => self.wram[(addr - 0xE000) as usize] = val,
            0xFE00..=0xFE9F => self.ppu.write_oam(addr, val),
            0xFEA0..=0xFEFF => {}
            0xFF00 => self.joypad.write(val),
            0xFF01..=0xFF02 => self.serial.write(addr, val),
            0xFF04..=0xFF07 => self.timer.write(addr, val),
            0xFF0F => self.interrupts.write_if(val),
            0xFF10..=0xFF3F => self.apu.write(addr, val),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => {
                if self.ppu.write_reg(addr, val) {
                    self.interrupts.request(Interrupt::Stat);
                }
            }
            0xFF46 => {
                // OAM DMA transfer
                let base = (val as u16) << 8;
                for i in 0..0xA0u16 {
                    let b = self.read_byte(base + i);
                    self.ppu.dma_write_oam(i as usize, b);
                }
            }
            0xFF50 => {
                if val != 0 {
                    self.boot_rom_enabled = false;
                }
            }
            0xFF03 | 0xFF08..=0xFF0E | 0xFF4C..=0xFF4F | 0xFF51..=0xFF7F => {
                self.io_stub[(addr - 0xFF00) as usize] = val;
            }
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize] = val,
            0xFFFF => self.interrupts.ie = val,
        }
    }

    /// CPU memory read: advances 2 T-cycles, reads at T2, advances 2 T-cycles.
    pub fn cpu_read(&mut self, addr: u16) -> u8 {
        self.tick_t_cycles(2);
        let val = self.read_byte(addr);
        self.tick_t_cycles(2);
        val
    }

    /// CPU memory write: advances 2 T-cycles, commits write at T2, advances 2 T-cycles.
    pub fn cpu_write(&mut self, addr: u16, val: u8) {
        self.tick_t_cycles(2);
        self.write_byte(addr, val);
        self.tick_t_cycles(2);
    }

    /// Advances all bus-attached hardware components by 1 M-cycle (4 T-cycles).
    pub fn tick_m_cycle(&mut self) {
        self.tick_t_cycles(4);
    }

    fn tick_t_cycles(&mut self, t: u16) {
        self.total_t_cycles += t as u64;
        self.cartridge.tick(t);
        self.apu.tick(t);
        if let Some(irq) = self.timer.tick(t) {
            self.interrupts.request(irq);
        }
        if let Some(irq) = self.serial.tick(t) {
            self.interrupts.request(irq);
        }
        let (vblank, stat) = self.ppu.tick(t);
        if vblank {
            self.interrupts.request(Interrupt::VBlank);
        }
        if stat {
            self.interrupts.request(Interrupt::Stat);
        }
    }
}
