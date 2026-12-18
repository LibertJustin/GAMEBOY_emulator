use serde::{Deserialize, Serialize};

const DIVISORS: [u16; 8] = [8, 16, 32, 48, 64, 80, 96, 112];

/// Channel 4 White Noise Generator (15-bit / 7-bit LFSR).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoiseChannel {
    pub enabled: bool,
    dac_enabled: bool,

    length_counter: u8,
    length_enabled: bool,

    initial_volume: u8,
    env_add: bool,
    env_period: u8,
    env_timer: u8,
    volume: u8,

    clock_shift: u8,
    width_mode: bool,
    divisor_code: u8,
    freq_timer: u32,
    lfsr: u16,
}

impl NoiseChannel {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            initial_volume: 0,
            env_add: false,
            env_period: 0,
            env_timer: 0,
            volume: 0,
            clock_shift: 0,
            width_mode: false,
            divisor_code: 0,
            freq_timer: 0,
            lfsr: 0x7FFF,
        }
    }

    pub fn read_reg(&self, reg: u16) -> u8 {
        match reg {
            1 => 0xFF,
            2 => {
                ((self.initial_volume & 0x0F) << 4)
                    | (u8::from(self.env_add) << 3)
                    | (self.env_period & 0x07)
            }
            3 => {
                ((self.clock_shift & 0x0F) << 4)
                    | (u8::from(self.width_mode) << 3)
                    | (self.divisor_code & 0x07)
            }
            4 => 0xBF | (u8::from(self.length_enabled) << 6),
            _ => 0xFF,
        }
    }

    pub fn write_reg(&mut self, reg: u16, val: u8) {
        match reg {
            1 => {
                self.length_counter = 64 - (val & 0x3F);
            }
            2 => {
                self.initial_volume = (val >> 4) & 0x0F;
                self.env_add = (val & 0x08) != 0;
                self.env_period = val & 0x07;
                self.dac_enabled = (val & 0xF8) != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            3 => {
                self.clock_shift = (val >> 4) & 0x0F;
                self.width_mode = (val & 0x08) != 0;
                self.divisor_code = val & 0x07;
            }
            4 => {
                self.length_enabled = (val & 0x40) != 0;
                if (val & 0x80) != 0 {
                    self.trigger();
                }
            }
            _ => {}
        }
    }

    fn period_cycles(&self) -> u32 {
        (DIVISORS[self.divisor_code as usize] as u32) << self.clock_shift
    }

    fn trigger(&mut self) {
        self.enabled = self.dac_enabled;
        if self.length_counter == 0 {
            self.length_counter = 64;
        }
        self.freq_timer = self.period_cycles().max(8);
        self.lfsr = 0x7FFF;
        self.volume = self.initial_volume;
        self.env_timer = if self.env_period == 0 {
            8
        } else {
            self.env_period
        };
    }

    pub fn tick(&mut self, t_cycles: u16) {
        if !self.enabled {
            return;
        }
        let mut rem = t_cycles as u32;
        while rem > 0 {
            if self.freq_timer > rem {
                self.freq_timer -= rem;
                break;
            }
            rem -= self.freq_timer;
            self.freq_timer = self.period_cycles().max(8);

            let xor_bit = (self.lfsr & 0x01) ^ ((self.lfsr >> 1) & 0x01);
            self.lfsr = (self.lfsr >> 1) | (xor_bit << 14);
            if self.width_mode {
                self.lfsr = (self.lfsr & !(1 << 6)) | (xor_bit << 6);
            }
        }
    }

    pub fn tick_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

    pub fn tick_envelope(&mut self) {
        if self.env_period == 0 {
            return;
        }
        if self.env_timer > 0 {
            self.env_timer -= 1;
        }
        if self.env_timer == 0 {
            self.env_timer = self.env_period;
            if self.env_add && self.volume < 15 {
                self.volume += 1;
            } else if !self.env_add && self.volume > 0 {
                self.volume -= 1;
            }
        }
    }

    pub fn sample(&self) -> f32 {
        if !self.enabled || !self.dac_enabled {
            return 0.0;
        }
        let dac_in = if (self.lfsr & 0x01) == 0 {
            self.volume
        } else {
            0
        };
        (dac_in as f32 / 7.5) - 1.0
    }
}

impl Default for NoiseChannel {
    fn default() -> Self {
        Self::new()
    }
}
