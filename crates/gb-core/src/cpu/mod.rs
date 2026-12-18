pub mod alu;
pub mod instructions;
pub mod registers;

use serde::{Deserialize, Serialize};

use crate::bus::Bus;
use registers::Registers;

/// Sharp LR35902 CPU state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu {
    pub regs: Registers,
    pub ime: bool,
    pub ei_delay: u8,
    pub halted: bool,
    pub halt_bug: bool,
}

impl Cpu {
    pub fn new(use_boot_rom: bool) -> Self {
        let regs = if use_boot_rom {
            Registers::new_boot_rom()
        } else {
            Registers::new_dmg_post_boot()
        };
        Self {
            regs,
            ime: false,
            ei_delay: 0,
            halted: false,
            halt_bug: false,
        }
    }

    /// Executes one CPU instruction (or services a pending interrupt / idles 1 M-cycle if halted).
    /// Returns the number of M-cycles consumed.
    pub fn step(&mut self, bus: &mut Bus) -> u8 {
        let start_t = bus.total_t_cycles;

        let pending = bus.interrupts.highest_pending();
        if pending.is_some() {
            self.halted = false;
        }

        if self.ime {
            if let Some(intr) = pending {
                self.service_interrupt(bus, intr);
                return ((bus.total_t_cycles - start_t) / 4) as u8;
            }
        }

        if self.halted {
            bus.tick_m_cycle();
        } else {
            let opcode = self.fetch_byte(bus);
            self.execute(bus, opcode);
        }

        if self.ei_delay > 0 {
            self.ei_delay -= 1;
            if self.ei_delay == 0 {
                self.ime = true;
            }
        }

        ((bus.total_t_cycles - start_t) / 4) as u8
    }

    fn service_interrupt(&mut self, bus: &mut Bus, intr: crate::interrupts::Interrupt) {
        self.ime = false;
        self.ei_delay = 0;
        bus.interrupts.if_reg &= !intr.mask();

        bus.tick_m_cycle();
        bus.tick_m_cycle();
        self.push_word(bus, self.regs.pc);
        bus.tick_m_cycle();
        self.regs.pc = intr.vector();
    }

    #[inline]
    pub(crate) fn fetch_byte(&mut self, bus: &mut Bus) -> u8 {
        let byte = bus.cpu_read(self.regs.pc);
        if self.halt_bug {
            self.halt_bug = false;
        } else {
            self.regs.pc = self.regs.pc.wrapping_add(1);
        }
        byte
    }

    #[inline]
    pub(crate) fn fetch_word(&mut self, bus: &mut Bus) -> u16 {
        let lo = self.fetch_byte(bus) as u16;
        let hi = self.fetch_byte(bus) as u16;
        (hi << 8) | lo
    }

    #[inline]
    pub(crate) fn push_word(&mut self, bus: &mut Bus, val: u16) {
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.cpu_write(self.regs.sp, (val >> 8) as u8);
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.cpu_write(self.regs.sp, val as u8);
    }

    #[inline]
    pub(crate) fn pop_word(&mut self, bus: &mut Bus) -> u16 {
        let lo = bus.cpu_read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        let hi = bus.cpu_read(self.regs.sp) as u16;
        self.regs.sp = self.regs.sp.wrapping_add(1);
        (hi << 8) | lo
    }

    /// Formats a Game Boy Doctor trace line for the current state before stepping.
    pub fn doctor_line(&self, bus: &Bus) -> String {
        let pc = self.regs.pc;
        format!(
            "A:{:02X} F:{:02X} B:{:02X} C:{:02X} D:{:02X} E:{:02X} H:{:02X} L:{:02X} SP:{:04X} PC:{:04X} PCMEM:{:02X},{:02X},{:02X},{:02X}",
            self.regs.a,
            self.regs.f(),
            self.regs.b,
            self.regs.c,
            self.regs.d,
            self.regs.e,
            self.regs.h,
            self.regs.l,
            self.regs.sp,
            pc,
            bus.read_byte(pc),
            bus.read_byte(pc.wrapping_add(1)),
            bus.read_byte(pc.wrapping_add(2)),
            bus.read_byte(pc.wrapping_add(3)),
        )
    }
}
