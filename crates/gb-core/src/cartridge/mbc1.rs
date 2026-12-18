use serde::{Deserialize, Serialize};

/// MBC1 Memory Bank Controller (up to 2 MB ROM / 32 KB RAM).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mbc1 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_banks: usize,
    ram_banks: usize,
    ram_enabled: bool,
    rom_bank_low: u8,
    bank_high: u8,
    mode: u8,
}

impl Mbc1 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        let rom_banks = (rom.len() / 0x4000).max(1);
        let ram_banks = (ram_size / 0x2000).max(if ram_size > 0 { 1 } else { 0 });
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_banks,
            ram_banks,
            ram_enabled: false,
            rom_bank_low: 1,
            bank_high: 0,
            mode: 0,
        }
    }

    fn effective_rom_bank_0(&self) -> usize {
        if self.mode == 0 {
            0
        } else {
            ((self.bank_high as usize) << 5) % self.rom_banks
        }
    }

    fn effective_rom_bank_n(&self) -> usize {
        let low = if self.rom_bank_low == 0 {
            1
        } else {
            self.rom_bank_low as usize
        };
        let bank = ((self.bank_high as usize) << 5) | low;
        bank % self.rom_banks
    }

    fn effective_ram_bank(&self) -> usize {
        if self.ram_banks == 0 {
            0
        } else if self.mode == 0 {
            0
        } else {
            (self.bank_high as usize) % self.ram_banks
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let bank = if addr < 0x4000 {
            self.effective_rom_bank_0()
        } else {
            self.effective_rom_bank_n()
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
            0x2000..=0x3FFF => {
                self.rom_bank_low = val & 0x1F;
            }
            0x4000..=0x5FFF => {
                self.bank_high = val & 0x03;
            }
            0x6000..=0x7FFF => {
                self.mode = val & 0x01;
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_enabled || self.ram.is_empty() {
            return 0xFF;
        }
        let bank = self.effective_ram_bank();
        let offset = (addr - 0xA000) as usize;
        self.ram
            .get(bank * 0x2000 + offset)
            .copied()
            .unwrap_or(0xFF)
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_enabled || self.ram.is_empty() {
            return;
        }
        let bank = self.effective_ram_bank();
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
