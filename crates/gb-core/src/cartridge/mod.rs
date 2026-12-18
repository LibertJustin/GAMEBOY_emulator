pub mod mbc1;
pub mod mbc2;
pub mod mbc3;
pub mod mbc5;
pub mod rom_only;

use serde::{Deserialize, Serialize};

use mbc1::Mbc1;
use mbc2::Mbc2;
use mbc3::Mbc3;
use mbc5::Mbc5;
use rom_only::RomOnly;

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Mapper {
    RomOnly(RomOnly),
    Mbc1(Mbc1),
    Mbc2(Mbc2),
    Mbc3(Mbc3),
    Mbc5(Mbc5),
}

/// Loaded Game Boy cartridge with header metadata and active MBC mapper.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cartridge {
    pub title: String,
    pub cartridge_type: u8,
    pub has_battery: bool,
    mapper: Mapper,
}

impl Cartridge {
    pub fn from_bytes(rom: Vec<u8>) -> Result<Self, String> {
        if rom.len() < 0x0150 {
            return Err("ROM is smaller than 0x0150 header bytes".to_string());
        }

        let title_bytes = &rom[0x0134..=0x0143];
        let title_end = title_bytes
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(title_bytes.len());
        let title = String::from_utf8_lossy(&title_bytes[..title_end])
            .trim()
            .to_string();

        let cartridge_type = rom[0x0147];
        let ram_size = decode_ram_size(rom[0x0149]);
        let has_battery = matches!(
            cartridge_type,
            0x03 | 0x06 | 0x09 | 0x0F | 0x10 | 0x13 | 0x1B | 0x1E
        );

        let mapper = match cartridge_type {
            0x00 | 0x08 | 0x09 => Mapper::RomOnly(RomOnly::new(rom, ram_size)),
            0x01..=0x03 => Mapper::Mbc1(Mbc1::new(rom, ram_size)),
            0x05 | 0x06 => Mapper::Mbc2(Mbc2::new(rom)),
            0x0F..=0x13 => Mapper::Mbc3(Mbc3::new(rom, ram_size)),
            0x19..=0x1E => Mapper::Mbc5(Mbc5::new(rom, ram_size)),
            other => {
                return Err(format!("Unsupported cartridge type: 0x{other:02X}"));
            }
        };

        Ok(Self {
            title,
            cartridge_type,
            has_battery,
            mapper,
        })
    }

    pub fn tick(&mut self, t_cycles: u16) {
        if let Mapper::Mbc3(m) = &mut self.mapper {
            m.tick(t_cycles);
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        match &self.mapper {
            Mapper::RomOnly(m) => m.read_rom(addr),
            Mapper::Mbc1(m) => m.read_rom(addr),
            Mapper::Mbc2(m) => m.read_rom(addr),
            Mapper::Mbc3(m) => m.read_rom(addr),
            Mapper::Mbc5(m) => m.read_rom(addr),
        }
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match &mut self.mapper {
            Mapper::RomOnly(m) => m.write_rom(addr, val),
            Mapper::Mbc1(m) => m.write_rom(addr, val),
            Mapper::Mbc2(m) => m.write_rom(addr, val),
            Mapper::Mbc3(m) => m.write_rom(addr, val),
            Mapper::Mbc5(m) => m.write_rom(addr, val),
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        match &self.mapper {
            Mapper::RomOnly(m) => m.read_ram(addr),
            Mapper::Mbc1(m) => m.read_ram(addr),
            Mapper::Mbc2(m) => m.read_ram(addr),
            Mapper::Mbc3(m) => m.read_ram(addr),
            Mapper::Mbc5(m) => m.read_ram(addr),
        }
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        match &mut self.mapper {
            Mapper::RomOnly(m) => m.write_ram(addr, val),
            Mapper::Mbc1(m) => m.write_ram(addr, val),
            Mapper::Mbc2(m) => m.write_ram(addr, val),
            Mapper::Mbc3(m) => m.write_ram(addr, val),
            Mapper::Mbc5(m) => m.write_ram(addr, val),
        }
    }

    pub fn save_ram(&self) -> Option<&[u8]> {
        if !self.has_battery {
            return None;
        }
        let ram = match &self.mapper {
            Mapper::RomOnly(m) => m.ram(),
            Mapper::Mbc1(m) => m.ram(),
            Mapper::Mbc2(m) => m.ram(),
            Mapper::Mbc3(m) => m.ram(),
            Mapper::Mbc5(m) => m.ram(),
        };
        if ram.is_empty() {
            None
        } else {
            Some(ram)
        }
    }

    pub fn load_save_ram(&mut self, data: &[u8]) {
        if !self.has_battery {
            return;
        }
        match &mut self.mapper {
            Mapper::RomOnly(m) => m.load_ram(data),
            Mapper::Mbc1(m) => m.load_ram(data),
            Mapper::Mbc2(m) => m.load_ram(data),
            Mapper::Mbc3(m) => m.load_ram(data),
            Mapper::Mbc5(m) => m.load_ram(data),
        }
    }
}

fn decode_ram_size(code: u8) -> usize {
    match code {
        0x00 => 0,
        0x01 => 2 * 1024,
        0x02 => 8 * 1024,
        0x03 => 32 * 1024,
        0x04 => 128 * 1024,
        0x05 => 64 * 1024,
        _ => 0,
    }
}
