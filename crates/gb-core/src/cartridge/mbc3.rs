use serde::{Deserialize, Serialize};

const T_CYCLES_PER_SECOND: u32 = 4_194_304;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RtcState {
    seconds: u8,
    minutes: u8,
    hours: u8,
    day_low: u8,
    day_high: u8,
}

impl RtcState {
    fn read(&self, reg: u8) -> u8 {
        match reg {
            0x08 => self.seconds,
            0x09 => self.minutes,
            0x0A => self.hours,
            0x0B => self.day_low,
            0x0C => self.day_high,
            _ => 0xFF,
        }
    }

    fn write(&mut self, reg: u8, val: u8) {
        match reg {
            0x08 => self.seconds = val % 60,
            0x09 => self.minutes = val % 60,
            0x0A => self.hours = val % 24,
            0x0B => self.day_low = val,
            0x0C => self.day_high = val & 0xC1,
            _ => {}
        }
    }

    fn tick_one_second(&mut self) {
        if (self.day_high & 0x40) != 0 {
            return; // RTC halted
        }
        self.seconds += 1;
        if self.seconds < 60 {
            return;
        }
        self.seconds = 0;
        self.minutes += 1;
        if self.minutes < 60 {
            return;
        }
        self.minutes = 0;
        self.hours += 1;
        if self.hours < 24 {
            return;
        }
        self.hours = 0;
        let days = ((self.day_high as u16 & 0x01) << 8) | (self.day_low as u16);
        let next_days = days + 1;
        if next_days > 511 {
            self.day_high |= 0x80; // Day counter carry
            self.day_high &= !0x01;
            self.day_low = 0;
        } else {
            self.day_low = next_days as u8;
            self.day_high = (self.day_high & !0x01) | (((next_days >> 8) as u8) & 0x01);
        }
    }
}

/// MBC3 Memory Bank Controller (up to 2 MB ROM / 32 KB RAM + Real-Time Clock).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mbc3 {
    rom: Vec<u8>,
    ram: Vec<u8>,
    rom_banks: usize,
    ram_banks: usize,
    ram_rtc_enabled: bool,
    rom_bank: usize,
    ram_or_rtc_select: u8,
    latch_prev: u8,
    rtc_live: RtcState,
    rtc_latched: RtcState,
    rtc_cycle_accum: u32,
}

impl Mbc3 {
    pub fn new(rom: Vec<u8>, ram_size: usize) -> Self {
        let rom_banks = (rom.len() / 0x4000).max(1);
        let ram_banks = (ram_size / 0x2000).max(if ram_size > 0 { 1 } else { 0 });
        Self {
            rom,
            ram: vec![0xFF; ram_size],
            rom_banks,
            ram_banks,
            ram_rtc_enabled: false,
            rom_bank: 1,
            ram_or_rtc_select: 0,
            latch_prev: 0xFF,
            rtc_live: RtcState::default(),
            rtc_latched: RtcState::default(),
            rtc_cycle_accum: 0,
        }
    }

    pub fn tick(&mut self, t_cycles: u16) {
        self.rtc_cycle_accum += t_cycles as u32;
        while self.rtc_cycle_accum >= T_CYCLES_PER_SECOND {
            self.rtc_cycle_accum -= T_CYCLES_PER_SECOND;
            self.rtc_live.tick_one_second();
        }
    }

    pub fn tick_seconds(&mut self, secs: u64) {
        for _ in 0..secs {
            self.rtc_live.tick_one_second();
        }
    }

    pub fn read_rom(&self, addr: u16) -> u8 {
        let bank = if addr < 0x4000 {
            0
        } else {
            self.rom_bank % self.rom_banks
        };
        let offset = (addr as usize) & 0x3FFF;
        self.rom
            .get(bank * 0x4000 + offset)
            .copied()
            .unwrap_or(0xFF)
    }

    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match addr {
            0x0000..=0x1FFF => {
                self.ram_rtc_enabled = (val & 0x0F) == 0x0A;
            }
            0x2000..=0x3FFF => {
                let bank = (val & 0x7F) as usize;
                self.rom_bank = if bank == 0 { 1 } else { bank };
            }
            0x4000..=0x5FFF => {
                self.ram_or_rtc_select = val;
            }
            0x6000..=0x7FFF => {
                if self.latch_prev == 0x00 && val == 0x01 {
                    self.rtc_latched = self.rtc_live.clone();
                }
                self.latch_prev = val;
            }
            _ => {}
        }
    }

    pub fn read_ram(&self, addr: u16) -> u8 {
        if !self.ram_rtc_enabled {
            return 0xFF;
        }
        match self.ram_or_rtc_select {
            0x00..=0x03 => {
                if self.ram.is_empty() || self.ram_banks == 0 {
                    return 0xFF;
                }
                let bank = (self.ram_or_rtc_select as usize) % self.ram_banks;
                let offset = (addr - 0xA000) as usize;
                self.ram
                    .get(bank * 0x2000 + offset)
                    .copied()
                    .unwrap_or(0xFF)
            }
            0x08..=0x0C => self.rtc_latched.read(self.ram_or_rtc_select),
            _ => 0xFF,
        }
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if !self.ram_rtc_enabled {
            return;
        }
        match self.ram_or_rtc_select {
            0x00..=0x03 => {
                if self.ram.is_empty() || self.ram_banks == 0 {
                    return;
                }
                let bank = (self.ram_or_rtc_select as usize) % self.ram_banks;
                let offset = (addr - 0xA000) as usize;
                if let Some(slot) = self.ram.get_mut(bank * 0x2000 + offset) {
                    *slot = val;
                }
            }
            0x08..=0x0C => {
                self.rtc_live.write(self.ram_or_rtc_select, val);
                self.rtc_latched.write(self.ram_or_rtc_select, val);
            }
            _ => {}
        }
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn load_ram(&mut self, data: &[u8]) {
        let len = self.ram.len().min(data.len());
        self.ram[..len].copy_from_slice(&data[..len]);
    }
}
