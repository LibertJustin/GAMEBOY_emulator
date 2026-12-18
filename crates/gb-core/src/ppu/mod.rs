pub mod fetcher;
pub mod registers;

use serde::{Deserialize, Serialize};

use registers::PpuRegisters;

pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;

/// DMG-01 Picture Processing Unit (`160x144`, 4 shades `0..=3`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ppu {
    pub regs: PpuRegisters,
    vram: Vec<u8>,
    oam: Vec<u8>,
    framebuffer: Vec<u8>,

    mode: u8,
    dot: u16,
    window_line_counter: u8,
    prev_stat_line: bool,
    pub frame_ready: bool,
}

impl Ppu {
    pub fn new(use_boot_rom: bool) -> Self {
        Self {
            regs: PpuRegisters::new(use_boot_rom),
            vram: vec![0x00; 0x2000],
            oam: vec![0x00; 0xA0],
            framebuffer: vec![0x00; SCREEN_WIDTH * SCREEN_HEIGHT],
            mode: if use_boot_rom { 0 } else { 2 },
            dot: 0,
            window_line_counter: 0,
            prev_stat_line: false,
            frame_ready: false,
        }
    }

    pub fn framebuffer(&self) -> &[u8] {
        &self.framebuffer
    }

    pub fn read_vram(&self, addr: u16) -> u8 {
        if self.regs.lcd_enabled() && self.mode == 3 {
            0xFF
        } else {
            self.vram[(addr - 0x8000) as usize]
        }
    }

    pub fn write_vram(&mut self, addr: u16, val: u8) {
        if !(self.regs.lcd_enabled() && self.mode == 3) {
            self.vram[(addr - 0x8000) as usize] = val;
        }
    }

    pub fn read_oam(&self, addr: u16) -> u8 {
        if self.regs.lcd_enabled() && (self.mode == 2 || self.mode == 3) {
            0xFF
        } else {
            self.oam[(addr - 0xFE00) as usize]
        }
    }

    pub fn write_oam(&mut self, addr: u16, val: u8) {
        if !(self.regs.lcd_enabled() && (self.mode == 2 || self.mode == 3)) {
            self.oam[(addr - 0xFE00) as usize] = val;
        }
    }

    pub fn dma_write_oam(&mut self, idx: usize, val: u8) {
        if idx < self.oam.len() {
            self.oam[idx] = val;
        }
    }

    pub fn read_reg(&self, addr: u16) -> u8 {
        match addr {
            0xFF40 => self.regs.lcdc,
            0xFF41 => {
                let lyc_eq = u8::from(self.regs.ly == self.regs.lyc) << 2;
                let mode_bits = if self.regs.lcd_enabled() {
                    self.mode & 0x03
                } else {
                    0
                };
                0x80 | (self.regs.stat & 0x78) | lyc_eq | mode_bits
            }
            0xFF42 => self.regs.scy,
            0xFF43 => self.regs.scx,
            0xFF44 => self.regs.ly,
            0xFF45 => self.regs.lyc,
            0xFF47 => self.regs.bgp,
            0xFF48 => self.regs.obp0,
            0xFF49 => self.regs.obp1,
            0xFF4A => self.regs.wy,
            0xFF4B => self.regs.wx,
            _ => 0xFF,
        }
    }

    /// Writes a PPU register and returns `true` if a STAT interrupt rising edge occurred.
    pub fn write_reg(&mut self, addr: u16, val: u8) -> bool {
        match addr {
            0xFF40 => {
                let was_enabled = self.regs.lcd_enabled();
                self.regs.lcdc = val;
                let is_enabled = self.regs.lcd_enabled();
                if was_enabled && !is_enabled {
                    self.regs.ly = 0;
                    self.dot = 0;
                    self.mode = 0;
                    self.window_line_counter = 0;
                    self.prev_stat_line = false;
                    self.framebuffer.fill(0);
                } else if !was_enabled && is_enabled {
                    self.dot = 0;
                    self.mode = 2;
                }
            }
            0xFF41 => {
                self.regs.stat = val & 0x78;
            }
            0xFF42 => self.regs.scy = val,
            0xFF43 => self.regs.scx = val,
            0xFF44 => {} // LY is read-only
            0xFF45 => self.regs.lyc = val,
            0xFF47 => self.regs.bgp = val,
            0xFF48 => self.regs.obp0 = val,
            0xFF49 => self.regs.obp1 = val,
            0xFF4A => self.regs.wy = val,
            0xFF4B => self.regs.wx = val,
            _ => {}
        }
        self.update_stat_irq()
    }

    fn update_stat_irq(&mut self) -> bool {
        if !self.regs.lcd_enabled() {
            self.prev_stat_line = false;
            return false;
        }
        let lyc_hit = (self.regs.ly == self.regs.lyc) && ((self.regs.stat & 0x40) != 0);
        let mode2_hit = (self.mode == 2) && ((self.regs.stat & 0x20) != 0);
        let mode1_hit = (self.mode == 1) && ((self.regs.stat & 0x10) != 0);
        let mode0_hit = (self.mode == 0) && ((self.regs.stat & 0x08) != 0);

        let line = lyc_hit || mode2_hit || mode1_hit || mode0_hit;
        let rising = !self.prev_stat_line && line;
        self.prev_stat_line = line;
        rising
    }

    /// Advances the PPU by `t_cycles`. Returns `(vblank_irq, stat_irq)`.
    pub fn tick(&mut self, t_cycles: u16) -> (bool, bool) {
        if !self.regs.lcd_enabled() {
            return (false, false);
        }

        let mut vblank_irq = false;
        let mut stat_irq = false;

        for _ in 0..t_cycles {
            self.dot += 1;

            if self.regs.ly < 144 {
                if self.dot == 80 {
                    self.mode = 3;
                } else if self.dot == 252 {
                    let y = self.regs.ly as usize;
                    let start = y * SCREEN_WIDTH;
                    let line_slice = &mut self.framebuffer[start..start + SCREEN_WIDTH];
                    if fetcher::render_scanline(
                        &self.regs,
                        &self.vram,
                        &self.oam,
                        self.window_line_counter,
                        line_slice,
                    ) {
                        self.window_line_counter = self.window_line_counter.wrapping_add(1);
                    }
                    self.mode = 0;
                }
            }

            if self.dot >= 456 {
                self.dot = 0;
                self.regs.ly += 1;

                if self.regs.ly == 144 {
                    self.mode = 1;
                    self.window_line_counter = 0;
                    self.frame_ready = true;
                    vblank_irq = true;
                } else if self.regs.ly >= 154 {
                    self.regs.ly = 0;
                    self.mode = 2;
                } else if self.regs.ly < 144 {
                    self.mode = 2;
                }
            }

            if self.update_stat_irq() {
                stat_irq = true;
            }
        }

        (vblank_irq, stat_irq)
    }
}
