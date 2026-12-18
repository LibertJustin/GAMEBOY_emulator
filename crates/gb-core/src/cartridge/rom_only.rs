use serde::{Deserialize, Serialize};

/// Simple 32 KB ROM-Only cartridge (with optional 8 KB external RAM).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RomOnly {
    rom: Vec<u8>,
    ram: Vec<u8>,
}

impl RomOnly {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        Self {
            rom,
            ram: vec![0xFF; ram_size],
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        self.rom.get(addr as usize).copied().unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, _addr: u16, _val: u8) {}

    pub fn read_ram(&self, addr: u16) -> u8 {
        if self.ram.is_empty() {
            return 0xFF;
        }
        let idx = (addr - 0xA000) as usize % self.ram.len();
        self.ram[idx]
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if self.ram.is_empty() {
            return;
        }
        let idx = (addr - 0xA000) as usize % self.ram.len();
        self.ram[idx] = val;
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn load_ram(&mut self, data: &[u8]) {
        let len = self.ram.len().min(data.len());
        self.ram[..len].copy_from_slice(&data[..len]);
    }
}
