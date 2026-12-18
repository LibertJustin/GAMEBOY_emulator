use serde::{Deserialize, Serialize};

use crate::interrupts::Interrupt;

/// Game Boy joypad buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

/// Active-low 2x4 Joypad Matrix (`0xFF00`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Joypad {
    /// Bits 5..4 selection (0 = selected).
    select: u8,
    /// D-Pad state (bits 3..0 = Down, Up, Left, Right; 0 = pressed).
    dpad: u8,
    /// Action buttons state (bits 3..0 = Start, Select, B, A; 0 = pressed).
    action: u8,
}

impl Joypad {
    pub fn new() -> Self {
        Self {
            select: 0x30,
            dpad: 0x0F,
            action: 0x0F,
        }
    }

    pub fn read(&self) -> u8 {
        let mut lower = 0x0F;
        if (self.select & 0x10) == 0 {
            lower &= self.dpad;
        }
        if (self.select & 0x20) == 0 {
            lower &= self.action;
        }
        0xC0 | (self.select & 0x30) | lower
    }

    pub fn write(&mut self, val: u8) {
        self.select = val & 0x30;
    }

    /// Sets button state and returns `Some(Interrupt::Joypad)` on a `1 -> 0` transition.
    pub fn set_button(&mut self, button: Button, pressed: bool) -> Option<Interrupt> {
        let old_read = self.read() & 0x0F;
        let (target, bit) = match button {
            Button::Right => (&mut self.dpad, 0),
            Button::Left => (&mut self.dpad, 1),
            Button::Up => (&mut self.dpad, 2),
            Button::Down => (&mut self.dpad, 3),
            Button::A => (&mut self.action, 0),
            Button::B => (&mut self.action, 1),
            Button::Select => (&mut self.action, 2),
            Button::Start => (&mut self.action, 3),
        };
        if pressed {
            *target &= !(1 << bit);
        } else {
            *target |= 1 << bit;
        }
        let new_read = self.read() & 0x0F;
        if (old_read & !new_read) != 0 {
            Some(Interrupt::Joypad)
        } else {
            None
        }
    }
}

impl Default for Joypad {
    fn default() -> Self {
        Self::new()
    }
}
