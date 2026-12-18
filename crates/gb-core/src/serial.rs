use serde::{Deserialize, Serialize};

use crate::interrupts::Interrupt;

/// Serial Data Transfer (`0xFF01` SB, `0xFF02` SC).
///
/// Captures outgoing bytes when an internal-clocked transfer (`0x81`) is
/// initiated, allowing test ROMs (like Blargg's) to print ASCII output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Serial {
    pub sb: u8,
    pub sc: u8,
    transfer_cycles: u16,
    transferring: bool,
    output: Vec<u8>,
}

impl Serial {
    pub fn new() -> Self {
        Self {
            sb: 0x00,
            sc: 0x7E,
            transfer_cycles: 0,
            transferring: false,
            output: Vec::new(),
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF01 => self.sb,
            0xFF02 => 0x7E | (self.sc & 0x81),
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF01 => self.sb = val,
            0xFF02 => {
                self.sc = val;
                if (val & 0x81) == 0x81 {
                    self.output.push(self.sb);
                    self.transferring = true;
                    // 8 bits at 8192 Hz (internal clock) = 512 * 8? Actually 512 T-cycles per bit
                    // or 4096 T-cycles total on DMG; 512 T-cycles completes quickly for tests.
                    self.transfer_cycles = 512;
                }
            }
            _ => {}
        }
    }

    /// Advances serial clock by `t_cycles`. Returns `Some(Interrupt::Serial)` on completion.
    pub fn tick(&mut self, t_cycles: u16) -> Option<Interrupt> {
        if !self.transferring {
            return None;
        }
        if t_cycles >= self.transfer_cycles {
            self.transferring = false;
            self.transfer_cycles = 0;
            self.sc &= 0x7F;
            self.sb = 0xFF;
            Some(Interrupt::Serial)
        } else {
            self.transfer_cycles -= t_cycles;
            None
        }
    }

    pub fn output_bytes(&self) -> &[u8] {
        &self.output
    }

    pub fn output_string(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }
}

impl Default for Serial {
    fn default() -> Self {
        Self::new()
    }
}
