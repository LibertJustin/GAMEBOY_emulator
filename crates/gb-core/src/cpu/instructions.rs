use crate::bus::Bus;

use super::alu;
use super::Cpu;

impl Cpu {
    #[inline]
    fn read_r8(&mut self, bus: &mut Bus, idx: u8) -> u8 {
        match idx & 0x07 {
            0 => self.regs.b,
            1 => self.regs.c,
            2 => self.regs.d,
            3 => self.regs.e,
            4 => self.regs.h,
            5 => self.regs.l,
            6 => bus.cpu_read(self.regs.hl()),
            _ => self.regs.a,
        }
    }

    #[inline]
    fn write_r8(&mut self, bus: &mut Bus, idx: u8, val: u8) {
        match idx & 0x07 {
            0 => self.regs.b = val,
            1 => self.regs.c = val,
            2 => self.regs.d = val,
            3 => self.regs.e = val,
            4 => self.regs.h = val,
            5 => self.regs.l = val,
            6 => bus.cpu_write(self.regs.hl(), val),
            _ => self.regs.a = val,
        }
    }

    #[inline]
    fn read_r16_sp(&self, idx: u8) -> u16 {
        match idx & 0x03 {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.regs.hl(),
            _ => self.regs.sp,
        }
    }

    #[inline]
    fn write_r16_sp(&mut self, idx: u8, val: u16) {
        match idx & 0x03 {
            0 => self.regs.set_bc(val),
            1 => self.regs.set_de(val),
            2 => self.regs.set_hl(val),
            _ => self.regs.sp = val,
        }
    }

    #[inline]
    fn read_r16_af(&self, idx: u8) -> u16 {
        match idx & 0x03 {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => self.regs.hl(),
            _ => self.regs.af(),
        }
    }

    #[inline]
    fn write_r16_af(&mut self, idx: u8, val: u16) {
        match idx & 0x03 {
            0 => self.regs.set_bc(val),
            1 => self.regs.set_de(val),
            2 => self.regs.set_hl(val),
            _ => self.regs.set_af(val),
        }
    }

    #[inline]
    fn check_cc(&self, cc: u8) -> bool {
        match cc & 0x03 {
            0 => !self.regs.flag_z(),
            1 => self.regs.flag_z(),
            2 => !self.regs.flag_c(),
            _ => self.regs.flag_c(),
        }
    }

    #[inline]
    fn alu_op(&mut self, op_idx: u8, val: u8) {
        match op_idx & 0x07 {
            0 => alu::add_a(&mut self.regs, val, false),
            1 => alu::add_a(&mut self.regs, val, true),
            2 => alu::sub_a(&mut self.regs, val, false),
            3 => alu::sub_a(&mut self.regs, val, true),
            4 => alu::and_a(&mut self.regs, val),
            5 => alu::xor_a(&mut self.regs, val),
            6 => alu::or_a(&mut self.regs, val),
            _ => alu::cp_a(&mut self.regs, val),
        }
    }

    pub(crate) fn execute(&mut self, bus: &mut Bus, opcode: u8) {
        match opcode {
            0x00 => {} // NOP

            // LD rr, d16
            0x01 | 0x11 | 0x21 | 0x31 => {
                let val = self.fetch_word(bus);
                self.write_r16_sp(opcode >> 4, val);
            }

            // LD (BC/DE), A and LD (HL+/HL-), A
            0x02 => bus.cpu_write(self.regs.bc(), self.regs.a),
            0x12 => bus.cpu_write(self.regs.de(), self.regs.a),
            0x22 => {
                let hl = self.regs.hl();
                bus.cpu_write(hl, self.regs.a);
                self.regs.set_hl(hl.wrapping_add(1));
            }
            0x32 => {
                let hl = self.regs.hl();
                bus.cpu_write(hl, self.regs.a);
                self.regs.set_hl(hl.wrapping_sub(1));
            }

            // LD A, (BC/DE) and LD A, (HL+/HL-)
            0x0A => self.regs.a = bus.cpu_read(self.regs.bc()),
            0x1A => self.regs.a = bus.cpu_read(self.regs.de()),
            0x2A => {
                let hl = self.regs.hl();
                self.regs.a = bus.cpu_read(hl);
                self.regs.set_hl(hl.wrapping_add(1));
            }
            0x3A => {
                let hl = self.regs.hl();
                self.regs.a = bus.cpu_read(hl);
                self.regs.set_hl(hl.wrapping_sub(1));
            }

            // INC rr / DEC rr
            0x03 | 0x13 | 0x23 | 0x33 => {
                let idx = opcode >> 4;
                let val = self.read_r16_sp(idx).wrapping_add(1);
                self.write_r16_sp(idx, val);
                bus.tick_m_cycle();
            }
            0x0B | 0x1B | 0x2B | 0x3B => {
                let idx = opcode >> 4;
                let val = self.read_r16_sp(idx).wrapping_sub(1);
                self.write_r16_sp(idx, val);
                bus.tick_m_cycle();
            }

            // INC r8 / DEC r8
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let idx = opcode >> 3;
                let val = self.read_r8(bus, idx);
                let res = alu::inc_u8(&mut self.regs, val);
                self.write_r8(bus, idx, res);
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let idx = opcode >> 3;
                let val = self.read_r8(bus, idx);
                let res = alu::dec_u8(&mut self.regs, val);
                self.write_r8(bus, idx, res);
            }

            // LD r8, d8
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let val = self.fetch_byte(bus);
                self.write_r8(bus, opcode >> 3, val);
            }

            // Accumulator rotates (Z always cleared)
            0x07 => {
                let a = self.regs.a;
                self.regs.a = alu::rlc(&mut self.regs, a, false);
            }
            0x0F => {
                let a = self.regs.a;
                self.regs.a = alu::rrc(&mut self.regs, a, false);
            }
            0x17 => {
                let a = self.regs.a;
                self.regs.a = alu::rl(&mut self.regs, a, false);
            }
            0x1F => {
                let a = self.regs.a;
                self.regs.a = alu::rr(&mut self.regs, a, false);
            }

            // LD (a16), SP
            0x08 => {
                let addr = self.fetch_word(bus);
                bus.cpu_write(addr, self.regs.sp as u8);
                bus.cpu_write(addr.wrapping_add(1), (self.regs.sp >> 8) as u8);
            }

            // ADD HL, rr
            0x09 | 0x19 | 0x29 | 0x39 => {
                let val = self.read_r16_sp(opcode >> 4);
                alu::add_hl(&mut self.regs, val);
                bus.tick_m_cycle();
            }

            // STOP
            0x10 => {
                let _ = self.fetch_byte(bus);
            }

            // JR e8 / JR cc, e8
            0x18 => {
                let offset = self.fetch_byte(bus) as i8;
                self.regs.pc = self.regs.pc.wrapping_add(offset as i16 as u16);
                bus.tick_m_cycle();
            }
            0x20 | 0x28 | 0x30 | 0x38 => {
                let offset = self.fetch_byte(bus) as i8;
                if self.check_cc((opcode >> 3) & 0x03) {
                    self.regs.pc = self.regs.pc.wrapping_add(offset as i16 as u16);
                    bus.tick_m_cycle();
                }
            }

            // DAA, CPL, SCF, CCF
            0x27 => alu::daa(&mut self.regs),
            0x2F => {
                self.regs.a = !self.regs.a;
                let z = self.regs.flag_z();
                let c = self.regs.flag_c();
                self.regs.set_flags(z, true, true, c);
            }
            0x37 => {
                let z = self.regs.flag_z();
                self.regs.set_flags(z, false, false, true);
            }
            0x3F => {
                let z = self.regs.flag_z();
                let c = !self.regs.flag_c();
                self.regs.set_flags(z, false, false, c);
            }

            // HALT
            0x76 => {
                let pending = bus.interrupts.highest_pending().is_some();
                if !self.ime && pending {
                    self.halt_bug = true;
                } else {
                    self.halted = true;
                }
            }

            // LD r8, r8
            0x40..=0x7F => {
                let val = self.read_r8(bus, opcode);
                self.write_r8(bus, opcode >> 3, val);
            }

            // ALU A, r8
            0x80..=0xBF => {
                let val = self.read_r8(bus, opcode);
                self.alu_op(opcode >> 3, val);
            }

            // RET cc
            0xC0 | 0xC8 | 0xD0 | 0xD8 => {
                bus.tick_m_cycle();
                if self.check_cc((opcode >> 3) & 0x03) {
                    self.regs.pc = self.pop_word(bus);
                    bus.tick_m_cycle();
                }
            }

            // POP rr
            0xC1 | 0xD1 | 0xE1 | 0xF1 => {
                let val = self.pop_word(bus);
                self.write_r16_af(opcode >> 4, val);
            }

            // JP cc, a16
            0xC2 | 0xCA | 0xD2 | 0xDA => {
                let addr = self.fetch_word(bus);
                if self.check_cc((opcode >> 3) & 0x03) {
                    self.regs.pc = addr;
                    bus.tick_m_cycle();
                }
            }

            // JP a16
            0xC3 => {
                self.regs.pc = self.fetch_word(bus);
                bus.tick_m_cycle();
            }

            // CALL cc, a16
            0xC4 | 0xCC | 0xD4 | 0xDC => {
                let addr = self.fetch_word(bus);
                if self.check_cc((opcode >> 3) & 0x03) {
                    bus.tick_m_cycle();
                    self.push_word(bus, self.regs.pc);
                    self.regs.pc = addr;
                }
            }

            // PUSH rr
            0xC5 | 0xD5 | 0xE5 | 0xF5 => {
                let val = self.read_r16_af(opcode >> 4);
                bus.tick_m_cycle();
                self.push_word(bus, val);
            }

            // ALU A, d8
            0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => {
                let val = self.fetch_byte(bus);
                self.alu_op(opcode >> 3, val);
            }

            // RST vec
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                let vec = (opcode & 0x38) as u16;
                bus.tick_m_cycle();
                self.push_word(bus, self.regs.pc);
                self.regs.pc = vec;
            }

            // RET / RETI
            0xC9 => {
                self.regs.pc = self.pop_word(bus);
                bus.tick_m_cycle();
            }
            0xD9 => {
                self.regs.pc = self.pop_word(bus);
                bus.tick_m_cycle();
                self.ime = true;
                self.ei_delay = 0;
            }

            // CB prefix
            0xCB => {
                let cb = self.fetch_byte(bus);
                self.execute_cb(bus, cb);
            }

            // CALL a16
            0xCD => {
                let addr = self.fetch_word(bus);
                bus.tick_m_cycle();
                self.push_word(bus, self.regs.pc);
                self.regs.pc = addr;
            }

            // High-RAM / I/O loads
            0xE0 => {
                let offset = self.fetch_byte(bus) as u16;
                bus.cpu_write(0xFF00 + offset, self.regs.a);
            }
            0xF0 => {
                let offset = self.fetch_byte(bus) as u16;
                self.regs.a = bus.cpu_read(0xFF00 + offset);
            }
            0xE2 => bus.cpu_write(0xFF00 + (self.regs.c as u16), self.regs.a),
            0xF2 => self.regs.a = bus.cpu_read(0xFF00 + (self.regs.c as u16)),

            // ADD SP, e8 / LD HL, SP+e8
            0xE8 => {
                let offset = self.fetch_byte(bus) as i8;
                self.regs.sp = alu::add_sp_offset(&mut self.regs, offset);
                bus.tick_m_cycle();
                bus.tick_m_cycle();
            }
            0xF8 => {
                let offset = self.fetch_byte(bus) as i8;
                let res = alu::add_sp_offset(&mut self.regs, offset);
                self.regs.set_hl(res);
                bus.tick_m_cycle();
            }

            // JP HL / LD SP, HL
            0xE9 => self.regs.pc = self.regs.hl(),
            0xF9 => {
                self.regs.sp = self.regs.hl();
                bus.tick_m_cycle();
            }

            // LD (a16), A / LD A, (a16)
            0xEA => {
                let addr = self.fetch_word(bus);
                bus.cpu_write(addr, self.regs.a);
            }
            0xFA => {
                let addr = self.fetch_word(bus);
                self.regs.a = bus.cpu_read(addr);
            }

            // DI / EI
            0xF3 => {
                self.ime = false;
                self.ei_delay = 0;
            }
            0xFB => {
                if !self.ime && self.ei_delay == 0 {
                    self.ei_delay = 2;
                }
            }

            // Illegal/unused opcodes behave as NOP
            0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED | 0xF4 | 0xFC | 0xFD => {}
        }
    }

    fn execute_cb(&mut self, bus: &mut Bus, cb: u8) {
        let reg_idx = cb & 0x07;
        let op_idx = (cb >> 3) & 0x07;
        let val = self.read_r8(bus, reg_idx);

        match cb >> 6 {
            0 => {
                let res = match op_idx {
                    0 => alu::rlc(&mut self.regs, val, true),
                    1 => alu::rrc(&mut self.regs, val, true),
                    2 => alu::rl(&mut self.regs, val, true),
                    3 => alu::rr(&mut self.regs, val, true),
                    4 => alu::sla(&mut self.regs, val),
                    5 => alu::sra(&mut self.regs, val),
                    6 => alu::swap(&mut self.regs, val),
                    _ => alu::srl(&mut self.regs, val),
                };
                self.write_r8(bus, reg_idx, res);
            }
            1 => alu::bit(&mut self.regs, op_idx, val),
            2 => self.write_r8(bus, reg_idx, val & !(1 << op_idx)),
            _ => self.write_r8(bus, reg_idx, val | (1 << op_idx)),
        }
    }
}
