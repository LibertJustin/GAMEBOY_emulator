use serde::{Deserialize, Serialize};

const DUTY_TABLE: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1], // 12.5%
    [1, 0, 0, 0, 0, 0, 0, 1], // 25%
    [1, 0, 0, 0, 0, 1, 1, 1], // 50%
    [0, 1, 1, 1, 1, 1, 1, 0], // 75%
];

/// Square wave channel (Channel 1 with frequency sweep; Channel 2 without sweep).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquareChannel {
    has_sweep: bool,
    pub enabled: bool,
    dac_enabled: bool,

    // NRx0 (sweep)
    sweep_period: u8,
    sweep_negate: bool,
    sweep_shift: u8,
    sweep_timer: u8,
    sweep_enabled: bool,
    shadow_freq: u16,

    // NRx1 (duty & length)
    duty: u8,
    length_counter: u8,
    length_enabled: bool,

    // NRx2 (volume envelope)
    initial_volume: u8,
    env_add: bool,
    env_period: u8,
    env_timer: u8,
    volume: u8,

    // NRx3/NRx4 (frequency & timer)
    freq: u16,
    freq_timer: u16,
    duty_pos: u8,
}

impl SquareChannel {
    pub fn new(has_sweep: bool) -> Self {
        Self {
            has_sweep,
            enabled: false,
            dac_enabled: false,
            sweep_period: 0,
            sweep_negate: false,
            sweep_shift: 0,
            sweep_timer: 0,
            sweep_enabled: false,
            shadow_freq: 0,
            duty: 0,
            length_counter: 0,
            length_enabled: false,
            initial_volume: 0,
            env_add: false,
            env_period: 0,
            env_timer: 0,
            volume: 0,
            freq: 0,
            freq_timer: 0,
            duty_pos: 0,
        }
    }

    pub fn read_reg(&self, reg: u16) -> u8 {
        match reg {
            0 => {
                if self.has_sweep {
                    0x80 | ((self.sweep_period & 0x07) << 4)
                        | (u8::from(self.sweep_negate) << 3)
                        | (self.sweep_shift & 0x07)
                } else {
                    0xFF
                }
            }
            1 => ((self.duty & 0x03) << 6) | 0x3F,
            2 => {
                ((self.initial_volume & 0x0F) << 4)
                    | (u8::from(self.env_add) << 3)
                    | (self.env_period & 0x07)
            }
            3 => 0xFF,
            4 => 0xBF | (u8::from(self.length_enabled) << 6),
            _ => 0xFF,
        }
    }

    pub fn write_reg(&mut self, reg: u16, val: u8) {
        match reg {
            0 if self.has_sweep => {
                self.sweep_period = (val >> 4) & 0x07;
                self.sweep_negate = (val & 0x08) != 0;
                self.sweep_shift = val & 0x07;
            }
            1 => {
                self.duty = (val >> 6) & 0x03;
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
                self.freq = (self.freq & 0x0700) | (val as u16);
            }
            4 => {
                self.freq = (self.freq & 0x00FF) | (((val as u16) & 0x07) << 8);
                self.length_enabled = (val & 0x40) != 0;
                if (val & 0x80) != 0 {
                    self.trigger();
                }
            }
            _ => {}
        }
    }

    fn trigger(&mut self) {
        self.enabled = self.dac_enabled;
        if self.length_counter == 0 {
            self.length_counter = 64;
        }
        self.freq_timer = (2048 - self.freq) * 4;
        self.volume = self.initial_volume;
        self.env_timer = if self.env_period == 0 {
            8
        } else {
            self.env_period
        };

        if self.has_sweep {
            self.shadow_freq = self.freq;
            self.sweep_timer = if self.sweep_period == 0 {
                8
            } else {
                self.sweep_period
            };
            self.sweep_enabled = self.sweep_period != 0 || self.sweep_shift != 0;
            if self.sweep_shift != 0 && self.calc_sweep_freq() > 2047 {
                self.enabled = false;
            }
        }
    }

    fn calc_sweep_freq(&self) -> u16 {
        let delta = self.shadow_freq >> self.sweep_shift;
        if self.sweep_negate {
            self.shadow_freq.saturating_sub(delta)
        } else {
            self.shadow_freq.saturating_add(delta)
        }
    }

    pub fn tick(&mut self, t_cycles: u16) {
        if !self.enabled {
            return;
        }
        let mut rem = t_cycles;
        while rem > 0 {
            if self.freq_timer > rem {
                self.freq_timer -= rem;
                break;
            }
            rem -= self.freq_timer;
            self.freq_timer = (2048 - self.freq).max(1) * 4;
            self.duty_pos = (self.duty_pos + 1) & 0x07;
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

    pub fn tick_sweep(&mut self) {
        if !self.has_sweep {
            return;
        }
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }
        if self.sweep_timer == 0 {
            self.sweep_timer = if self.sweep_period == 0 {
                8
            } else {
                self.sweep_period
            };
            if self.sweep_enabled && self.sweep_period != 0 {
                let next_freq = self.calc_sweep_freq();
                if next_freq <= 2047 && self.sweep_shift != 0 {
                    self.shadow_freq = next_freq;
                    self.freq = next_freq;
                    if self.calc_sweep_freq() > 2047 {
                        self.enabled = false;
                    }
                } else if next_freq > 2047 {
                    self.enabled = false;
                }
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
        let bit = DUTY_TABLE[self.duty as usize][self.duty_pos as usize];
        let dac_in = if bit != 0 { self.volume } else { 0 };
        (dac_in as f32 / 7.5) - 1.0
    }
}
