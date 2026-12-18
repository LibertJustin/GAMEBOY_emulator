use serde::{Deserialize, Serialize};

/// Hardware interrupt sources in priority order (bit 0 = highest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Interrupt {
    VBlank = 0,
    Stat = 1,
    Timer = 2,
    Serial = 3,
    Joypad = 4,
}

impl Interrupt {
    pub const fn mask(self) -> u8 {
        1 << (self as u8)
    }

    pub const fn vector(self) -> u16 {
        match self {
            Interrupt::VBlank => 0x0040,
            Interrupt::Stat => 0x0048,
            Interrupt::Timer => 0x0050,
            Interrupt::Serial => 0x0058,
            Interrupt::Joypad => 0x0060,
        }
    }

    pub const ALL: [Interrupt; 5] = [
        Interrupt::VBlank,
        Interrupt::Stat,
        Interrupt::Timer,
        Interrupt::Serial,
        Interrupt::Joypad,
    ];
}

/// Manages `IE` (`0xFFFF`) and `IF` (`0xFF0F`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterruptController {
    /// Interrupt Enable (`0xFFFF`).
    pub ie: u8,
    /// Interrupt Flag (`0xFF0F`), lower 5 bits active.
    pub if_reg: u8,
}

impl InterruptController {
    pub fn new() -> Self {
        Self {
            ie: 0x00,
            if_reg: 0xE1, // V-Blank flag set post-boot
        }
    }

    pub fn request(&mut self, interrupt: Interrupt) {
        self.if_reg |= interrupt.mask();
    }

    pub fn read_if(&self) -> u8 {
        0xE0 | (self.if_reg & 0x1F)
    }

    pub fn write_if(&mut self, val: u8) {
        self.if_reg = val & 0x1F;
    }

    /// Returns the highest-priority pending interrupt (`IE & IF & 0x1F != 0`).
    pub fn highest_pending(&self) -> Option<Interrupt> {
        let pending = self.ie & self.if_reg & 0x1F;
        if pending == 0 {
            return None;
        }
        Interrupt::ALL
            .into_iter()
            .find(|&intr| (pending & intr.mask()) != 0)
    }
}

impl Default for InterruptController {
    fn default() -> Self {
        Self::new()
    }
}
