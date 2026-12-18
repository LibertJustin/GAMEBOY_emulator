use serde::{Deserialize, Serialize};

/// PPU I/O Registers (`0xFF40–0xFF4B`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PpuRegisters {
    pub lcdc: u8,
    pub stat: u8,
    pub scy: u8,
    pub scx: u8,
    pub ly: u8,
    pub lyc: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,
}

impl PpuRegisters {
    pub fn new(use_boot_rom: bool) -> Self {
        if use_boot_rom {
            Self {
                lcdc: 0x00,
                stat: 0x00,
                scy: 0x00,
                scx: 0x00,
                ly: 0x00,
                lyc: 0x00,
                bgp: 0x00,
                obp0: 0x00,
                obp1: 0x00,
                wy: 0x00,
                wx: 0x00,
            }
        } else {
            Self {
                lcdc: 0x91,
                stat: 0x85,
                scy: 0x00,
                scx: 0x00,
                ly: 0x00,
                lyc: 0x00,
                bgp: 0xFC,
                obp0: 0xFF,
                obp1: 0xFF,
                wy: 0x00,
                wx: 0x00,
            }
        }
    }

    #[inline]
    pub fn lcd_enabled(&self) -> bool {
        (self.lcdc & 0x80) != 0
    }

    #[inline]
    pub fn window_tile_map_base(&self) -> u16 {
        if (self.lcdc & 0x40) != 0 {
            0x1C00
        } else {
            0x1800
        }
    }

    #[inline]
    pub fn window_enabled(&self) -> bool {
        (self.lcdc & 0x20) != 0
    }

    #[inline]
    pub fn bg_win_unsigned_tile_data(&self) -> bool {
        (self.lcdc & 0x10) != 0
    }

    #[inline]
    pub fn bg_tile_map_base(&self) -> u16 {
        if (self.lcdc & 0x08) != 0 {
            0x1C00
        } else {
            0x1800
        }
    }

    #[inline]
    pub fn obj_tall(&self) -> bool {
        (self.lcdc & 0x04) != 0
    }

    #[inline]
    pub fn obj_enabled(&self) -> bool {
        (self.lcdc & 0x02) != 0
    }

    #[inline]
    pub fn bg_win_enabled(&self) -> bool {
        (self.lcdc & 0x01) != 0
    }
}
