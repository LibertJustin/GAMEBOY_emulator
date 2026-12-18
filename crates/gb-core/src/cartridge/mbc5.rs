use serde::{Deserialize, Serialize};

/// MBC5 Memory Bank Controller (up to 8 MB ROM / 128 KB RAM, bank 0 allowed in 0x4000-0x7FFF).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mbc5 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_banks: usize,
    ram_banks: usize,
    ram_enabled: bool,
    rom_bank: usize,
    ram_bank: usize,
}

impl Mbc5 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        let rom_banks = (rom.len() / 0x4000).max(1);
        let ram_banks = (ram_size / 0x2000).max(if ram_size > 0 { 1 } else { 0 });
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_banks,
            ram_banks,
            ram_enabled: false,
            rom_bank: 1,
            ram_bank: 0,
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
        match addr {
            0x0000..=0x1FFF => {
                self.ram_enabled = (val & 0x0F) == 0x0A;
            }
            0x2000..=0x2FFF => {
                self.rom_bank = (self.rom_bank & 0x100) | (val as usize);
            }
            0x3000..=0x3FFF => {
                self.rom_bank = (self.rom_bank & 0x0FF) | (((val as usize) & 0x01) << 8);
            }
            0x4000..=0x5FFF => {
                self.ram_bank = (val & 0x0F) as usize;
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_enabled || self.ram.is_empty() || self.ram_banks == 0 {
            return 0xFF;
        }
        let bank = self.ram_bank % self.ram_banks;
        let offset = (addr - 0xA000) as usize;
        self.ram
            .get(bank * 0x2000 + offset)
            .copied()
            .unwrap_or(0xFF)
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_enabled || self.ram.is_empty() || self.ram_banks == 0 {
            return;
        }
        let bank = self.ram_bank % self.ram_banks;
        let offset = (addr - 0xA000) as usize;
        if let Some(slot) = self.ram.get_mut(bank * 0x2000 + offset) {
            *slot = val;
        }
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn load_ram(&mut self, data: &[u8]) {
        let len = self.ram.len().min(data.len());
        self.ram[..len].copy_from_slice(&data[..len]);
    }
}
