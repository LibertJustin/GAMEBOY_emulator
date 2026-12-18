use serde::{Deserialize, Serialize};

/// MBC2 Memory Bank Controller (up to 256 KB ROM, built-in 512x4-bit RAM).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mbc2 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_banks: usize,
    ram_enabled: bool,
    rom_bank: usize,
}

impl Mbc2 {
    pub fn new(rom: Vec<u8>) -> Self {
        let rom_banks = (rom.len() / 0x4000).max(1);
        Self {
            rom,
            ram: vec![0x0F; 512],
            rom_banks,
            ram_enabled: false,
            rom_bank: 1,
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let bank = if addr < 0x4000 {
            0
        } else {
            self.rom_bank % self.rom_banks
        };
        let offset = (addr as usize) & 0x3FFF;
        self.rom
            .get(bank * 0x4000 + offset)
            .copied()
            .unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        if addr <= 0x3FFF {
            if (addr & 0x0100) == 0 {
                self.ram_enabled = (val & 0x0F) == 0x0A;
            } else {
                let bank = (val & 0x0F) as usize;
                self.rom_bank = if bank == 0 { 1 } else { bank };
            }
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_enabled {
            return 0xFF;
        }
        let idx = (addr as usize) & 0x01FF;
        0xF0 | (self.ram[idx] & 0x0F)
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_enabled {
            return;
        }
        let idx = (addr as usize) & 0x01FF;
        self.ram[idx] = val & 0x0F;
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn load_ram(&mut self, data: &[u8]) {
        let len = self.ram.len().min(data.len());
        for (dst, &src) in self.ram[..len].iter_mut().zip(&data[..len]) {
            *dst = src & 0x0F;
        }
    }
}
