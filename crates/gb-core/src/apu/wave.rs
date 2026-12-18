use serde::{Deserialize, Serialize};

/// Channel 3 Programmable Wave (reads 32x 4-bit samples from `0xFF30..=0xFF3F`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveChannel {
    pub enabled: bool,
    dac_enabled: bool,
    length_counter: u16,
    length_enabled: bool,
    volume_code: u8,
    freq: u16,
    freq_timer: u16,
    sample_idx: u8,
    pub wave_ram: [u8; 16],
}

impl WaveChannel {
    pub fn new() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            volume_code: 0,
            freq: 0,
            freq_timer: 0,
            sample_idx: 0,
            wave_ram: [0; 16],
        }
    }

    pub fn read_reg(&self, reg: u16) -> u8 {
        match reg {
            0 => (u8::from(self.dac_enabled) << 7) | 0x7F,
            1 => 0xFF,
            2 => ((self.volume_code & 0x03) << 5) | 0x9F,
            3 => 0xFF,
            4 => 0xBF | (u8::from(self.length_enabled) << 6),
            _ => 0xFF,
        }
    }

    pub fn write_reg(&mut self, reg: u16, val: u8) {
        match reg {
            0 => {
                self.dac_enabled = (val & 0x80) != 0;
                if !self.dac_enabled {
                    self.enabled = false;
                }
            }
            1 => {
                self.length_counter = 256 - (val as u16);
            }
            2 => {
                self.volume_code = (val >> 5) & 0x03;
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
            self.length_counter = 256;
        }
        self.freq_timer = (2048 - self.freq) * 2;
        self.sample_idx = 0;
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
            self.freq_timer = (2048 - self.freq).max(1) * 2;
            self.sample_idx = (self.sample_idx + 1) & 31;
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

    pub fn sample(&self) -> f32 {
        if !self.enabled || !self.dac_enabled {
            return 0.0;
        }
        let byte = self.wave_ram[(self.sample_idx / 2) as usize];
        let nibble = if self.sample_idx.is_multiple_of(2) {
            byte >> 4
        } else {
            byte & 0x0F
        };
        let shifted = match self.volume_code {
            0 => 0,
            1 => nibble,
            2 => nibble >> 1,
            _ => nibble >> 2,
        };
        (shifted as f32 / 7.5) - 1.0
    }
}

impl Default for WaveChannel {
    fn default() -> Self {
        Self::new()
    }
}
