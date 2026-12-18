use super::registers::Registers;

#[inline]
pub fn add_a(regs: &mut Registers, val: u8, with_carry: bool) {
    let carry = u8::from(with_carry && regs.flag_c());
    let a = regs.a;
    let res = a.wrapping_add(val).wrapping_add(carry);
    let h = (a & 0x0F) + (val & 0x0F) + carry > 0x0F;
    let c = (a as u16) + (val as u16) + (carry as u16) > 0xFF;
    regs.a = res;
    regs.set_flags(res == 0, false, h, c);
}

#[inline]
pub fn sub_a(regs: &mut Registers, val: u8, with_carry: bool) {
    let carry = u8::from(with_carry && regs.flag_c());
    let a = regs.a;
    let res = a.wrapping_sub(val).wrapping_sub(carry);
    let h = (a & 0x0F) < (val & 0x0F) + carry;
    let c = (a as u16) < (val as u16) + (carry as u16);
    regs.a = res;
    regs.set_flags(res == 0, true, h, c);
}

#[inline]
pub fn and_a(regs: &mut Registers, val: u8) {
    regs.a &= val;
    regs.set_flags(regs.a == 0, false, true, false);
}

#[inline]
pub fn xor_a(regs: &mut Registers, val: u8) {
    regs.a ^= val;
    regs.set_flags(regs.a == 0, false, false, false);
}

#[inline]
pub fn or_a(regs: &mut Registers, val: u8) {
    regs.a |= val;
    regs.set_flags(regs.a == 0, false, false, false);
}

#[inline]
pub fn cp_a(regs: &mut Registers, val: u8) {
    let a = regs.a;
    let res = a.wrapping_sub(val);
    let h = (a & 0x0F) < (val & 0x0F);
    let c = a < val;
    regs.set_flags(res == 0, true, h, c);
}

#[inline]
pub fn inc_u8(regs: &mut Registers, val: u8) -> u8 {
    let res = val.wrapping_add(1);
    let h = (val & 0x0F) == 0x0F;
    let c = regs.flag_c();
    regs.set_flags(res == 0, false, h, c);
    res
}

#[inline]
pub fn dec_u8(regs: &mut Registers, val: u8) -> u8 {
    let res = val.wrapping_sub(1);
    let h = (val & 0x0F) == 0x00;
    let c = regs.flag_c();
    regs.set_flags(res == 0, true, h, c);
    res
}

#[inline]
pub fn add_hl(regs: &mut Registers, val: u16) {
    let hl = regs.hl();
    let res = hl.wrapping_add(val);
    let h = (hl & 0x0FFF) + (val & 0x0FFF) > 0x0FFF;
    let c = (hl as u32) + (val as u32) > 0xFFFF;
    let z = regs.flag_z();
    regs.set_hl(res);
    regs.set_flags(z, false, h, c);
}

/// Computes `SP + (offset as i8)` and sets `Z=0, N=0, H, C` from unsigned low-byte addition.
#[inline]
pub fn add_sp_offset(regs: &mut Registers, offset: i8) -> u16 {
    let sp = regs.sp;
    let off_u8 = offset as u8 as u16;
    let h = (sp & 0x000F) + (off_u8 & 0x000F) > 0x000F;
    let c = (sp & 0x00FF) + off_u8 > 0x00FF;
    regs.set_flags(false, false, h, c);
    sp.wrapping_add(offset as i16 as u16)
}

/// Decimal Adjust Accumulator (`DAA`, `0x27`).
#[inline]
pub fn daa(regs: &mut Registers) {
    let mut a = regs.a;
    let mut adjust = 0u8;
    let mut carry = regs.flag_c();

    if !regs.flag_n() {
        if regs.flag_h() || (a & 0x0F) > 0x09 {
            adjust |= 0x06;
        }
        if carry || a > 0x99 {
            adjust |= 0x60;
            carry = true;
        }
        a = a.wrapping_add(adjust);
    } else {
        if regs.flag_h() {
            adjust |= 0x06;
        }
        if carry {
            adjust |= 0x60;
        }
        a = a.wrapping_sub(adjust);
    }

    let n = regs.flag_n();
    regs.a = a;
    regs.set_flags(a == 0, n, false, carry);
}

#[inline]
pub fn rlc(regs: &mut Registers, val: u8, set_z: bool) -> u8 {
    let c = (val & 0x80) != 0;
    let res = val.rotate_left(1);
    regs.set_flags(set_z && res == 0, false, false, c);
    res
}

#[inline]
pub fn rrc(regs: &mut Registers, val: u8, set_z: bool) -> u8 {
    let c = (val & 0x01) != 0;
    let res = val.rotate_right(1);
    regs.set_flags(set_z && res == 0, false, false, c);
    res
}

#[inline]
pub fn rl(regs: &mut Registers, val: u8, set_z: bool) -> u8 {
    let old_c = u8::from(regs.flag_c());
    let new_c = (val & 0x80) != 0;
    let res = (val << 1) | old_c;
    regs.set_flags(set_z && res == 0, false, false, new_c);
    res
}

#[inline]
pub fn rr(regs: &mut Registers, val: u8, set_z: bool) -> u8 {
    let old_c = u8::from(regs.flag_c()) << 7;
    let new_c = (val & 0x01) != 0;
    let res = (val >> 1) | old_c;
    regs.set_flags(set_z && res == 0, false, false, new_c);
    res
}

#[inline]
pub fn sla(regs: &mut Registers, val: u8) -> u8 {
    let c = (val & 0x80) != 0;
    let res = val << 1;
    regs.set_flags(res == 0, false, false, c);
    res
}

#[inline]
pub fn sra(regs: &mut Registers, val: u8) -> u8 {
    let c = (val & 0x01) != 0;
    let res = (val >> 1) | (val & 0x80);
    regs.set_flags(res == 0, false, false, c);
    res
}

#[inline]
pub fn swap(regs: &mut Registers, val: u8) -> u8 {
    let res = val.rotate_left(4);
    regs.set_flags(res == 0, false, false, false);
    res
}

#[inline]
pub fn srl(regs: &mut Registers, val: u8) -> u8 {
    let c = (val & 0x01) != 0;
    let res = val >> 1;
    regs.set_flags(res == 0, false, false, c);
    res
}

#[inline]
pub fn bit(regs: &mut Registers, bit_idx: u8, val: u8) {
    let z = (val & (1 << bit_idx)) == 0;
    let c = regs.flag_c();
    regs.set_flags(z, false, true, c);
}
