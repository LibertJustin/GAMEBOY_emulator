use serde::{Deserialize, Serialize};

use crate::interrupts::Interrupt;

/// Cycle-accurate DMG-01 Timer (`0xFF04` DIV, `0xFF05` TIMA, `0xFF06` TMA, `0xFF07` TAC).
///
/// Uses a 16-bit internal system counter (`DIV` = upper 8 bits) and a falling-edge
/// multiplexer to drive `TIMA`, including the 4-T-cycle overflow reload delay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timer {
    internal_counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    overflow_countdown: Option<u8>,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            internal_counter: 0xABCC, // DMG post-boot DIV = 0xAB
            tima: 0x00,
            tma: 0x00,
            tac: 0xF8,
            overflow_countdown: None,
        }
    }

    const fn selected_bit(tac: u8) -> u16 {
        match tac & 0x03 {
            0 => 9, // 4,096 Hz (1024 T-cycles)
            1 => 3, // 262,144 Hz (16 T-cycles)
            2 => 5, // 65,536 Hz (64 T-cycles)
            _ => 7, // 16,384 Hz (256 T-cycles)
        }
    }

    const fn signal(counter: u16, tac: u8) -> bool {
        let enabled = (tac & 0x04) != 0;
        let bit = (counter >> Self::selected_bit(tac)) & 1;
        enabled && (bit != 0)
    }

    fn increment_tima(&mut self) {
        let (next, overflow) = self.tima.overflowing_add(1);
        self.tima = next;
        if overflow {
            // Hardware keeps TIMA at 0x00 for 4 T-cycles before reloading TMA & firing IRQ.
            self.overflow_countdown = Some(4);
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.internal_counter >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            0xFF07 => 0xF8 | (self.tac & 0x07),
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF04 => {
                let old_sig = Self::signal(self.internal_counter, self.tac);
                self.internal_counter = 0;
                let new_sig = Self::signal(self.internal_counter, self.tac);
                if old_sig && !new_sig {
                    self.increment_tima();
                }
            }
            0xFF05 => {
                // Writing to TIMA during the 4-T-cycle reload window cancels the TMA reload & IRQ.
                self.tima = val;
                self.overflow_countdown = None;
            }
            0xFF06 => {
                self.tma = val;
            }
            0xFF07 => {
                let old_sig = Self::signal(self.internal_counter, self.tac);
                self.tac = val & 0x07;
                let new_sig = Self::signal(self.internal_counter, self.tac);
                if old_sig && !new_sig {
                    self.increment_tima();
                }
            }
            _ => {}
        }
    }

    /// Advances the timer by `t_cycles` T-cycles. Returns `true` if a Timer interrupt was requested.
    pub fn tick(&mut self, t_cycles: u16) -> Option<Interrupt> {
        let mut irq = None;
        for _ in 0..t_cycles {
            if let Some(rem) = self.overflow_countdown {
                if rem <= 1 {
                    self.overflow_countdown = None;
                    self.tima = self.tma;
                    irq = Some(Interrupt::Timer);
                } else {
                    self.overflow_countdown = Some(rem - 1);
                }
            }

            let old_sig = Self::signal(self.internal_counter, self.tac);
            self.internal_counter = self.internal_counter.wrapping_add(1);
            let new_sig = Self::signal(self.internal_counter, self.tac);

            if old_sig && !new_sig {
                self.increment_tima();
            }
        }
        irq
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}
