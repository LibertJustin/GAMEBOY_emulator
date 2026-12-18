pub mod noise;
pub mod square;
pub mod wave;

use serde::{Deserialize, Serialize};

use noise::NoiseChannel;
use square::SquareChannel;
use wave::WaveChannel;

const CPU_CLOCK_HZ: f64 = 4_194_304.0;

/// 4-Channel DMG-01 Audio Processing Unit with 512 Hz Frame Sequencer and stereo downsampler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Apu {
    ch1: SquareChannel,
    ch2: SquareChannel,
    ch3: WaveChannel,
    ch4: NoiseChannel,

    nr50: u8,
    nr51: u8,
    power_on: bool,

    frame_seq_cycles: u16,
    frame_seq_step: u8,

    sample_rate: u32,
    sample_phase: f64,
    hp_in_l: f32,
    hp_out_l: f32,
    hp_in_r: f32,
    hp_out_r: f32,

    #[serde(skip)]
    sample_buffer: Vec<f32>,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ch1: SquareChannel::new(true),
            ch2: SquareChannel::new(false),
            ch3: WaveChannel::new(),
            ch4: NoiseChannel::new(),
            nr50: 0x77,
            nr51: 0xF3,
            power_on: true,
            frame_seq_cycles: 0,
            frame_seq_step: 0,
            sample_rate: 48_000,
            sample_phase: 0.0,
            hp_in_l: 0.0,
            hp_out_l: 0.0,
            hp_in_r: 0.0,
            hp_out_r: 0.0,
            sample_buffer: Vec::with_capacity(2048),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(8_000);
    }

    pub fn drain_samples(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.sample_buffer)
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10..=0xFF14 => self.ch1.read_reg(addr - 0xFF10),
            0xFF16..=0xFF19 => self.ch2.read_reg(addr - 0xFF15),
            0xFF1A..=0xFF1E => self.ch3.read_reg(addr - 0xFF1A),
            0xFF20..=0xFF23 => self.ch4.read_reg(addr - 0xFF1F),
            0xFF24 => self.nr50,
            0xFF25 => self.nr51,
            0xFF26 => {
                let mut status = 0x70;
                if self.power_on {
                    status |= 0x80;
                }
                if self.ch1.enabled {
                    status |= 0x01;
                }
                if self.ch2.enabled {
                    status |= 0x02;
                }
                if self.ch3.enabled {
                    status |= 0x04;
                }
                if self.ch4.enabled {
                    status |= 0x08;
                }
                status
            }
            0xFF30..=0xFF3F => self.ch3.wave_ram[(addr - 0xFF30) as usize],
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        if (0xFF30..=0xFF3F).contains(&addr) {
            self.ch3.wave_ram[(addr - 0xFF30) as usize] = val;
            return;
        }

        if addr == 0xFF26 {
            let next_power = (val & 0x80) != 0;
            if self.power_on && !next_power {
                for reg_addr in 0xFF10..=0xFF25 {
                    self.write_reg_unchecked(reg_addr, 0);
                }
                self.ch1.enabled = false;
                self.ch2.enabled = false;
                self.ch3.enabled = false;
                self.ch4.enabled = false;
            } else if !self.power_on && next_power {
                self.frame_seq_step = 0;
            }
            self.power_on = next_power;
            return;
        }

        if !self.power_on {
            return;
        }
        self.write_reg_unchecked(addr, val);
    }

    fn write_reg_unchecked(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF10..=0xFF14 => self.ch1.write_reg(addr - 0xFF10, val),
            0xFF16..=0xFF19 => self.ch2.write_reg(addr - 0xFF15, val),
            0xFF1A..=0xFF1E => self.ch3.write_reg(addr - 0xFF1A, val),
            0xFF20..=0xFF23 => self.ch4.write_reg(addr - 0xFF1F, val),
            0xFF24 => self.nr50 = val,
            0xFF25 => self.nr51 = val,
            _ => {}
        }
    }

    pub fn tick(&mut self, t_cycles: u16) {
        if self.power_on {
            self.ch1.tick(t_cycles);
            self.ch2.tick(t_cycles);
            self.ch3.tick(t_cycles);
            self.ch4.tick(t_cycles);

            self.frame_seq_cycles += t_cycles;
            while self.frame_seq_cycles >= 8192 {
                self.frame_seq_cycles -= 8192;
                self.step_frame_sequencer();
            }
        }

        let cycles_per_sample = CPU_CLOCK_HZ / (self.sample_rate as f64);
        self.sample_phase += t_cycles as f64;
        while self.sample_phase >= cycles_per_sample {
            self.sample_phase -= cycles_per_sample;
            let (l, r) = self.mix_stereo();
            self.sample_buffer.push(l);
            self.sample_buffer.push(r);
        }
    }

    fn step_frame_sequencer(&mut self) {
        match self.frame_seq_step {
            0 | 4 => {
                self.ch1.tick_length();
                self.ch2.tick_length();
                self.ch3.tick_length();
                self.ch4.tick_length();
            }
            2 | 6 => {
                self.ch1.tick_length();
                self.ch2.tick_length();
                self.ch3.tick_length();
                self.ch4.tick_length();
                self.ch1.tick_sweep();
            }
            7 => {
                self.ch1.tick_envelope();
                self.ch2.tick_envelope();
                self.ch4.tick_envelope();
            }
            _ => {}
        }
        self.frame_seq_step = (self.frame_seq_step + 1) & 0x07;
    }

    fn mix_stereo(&mut self) -> (f32, f32) {
        if !self.power_on {
            return (0.0, 0.0);
        }

        let s1 = self.ch1.sample();
        let s2 = self.ch2.sample();
        let s3 = self.ch3.sample();
        let s4 = self.ch4.sample();

        let mut left = 0.0f32;
        let mut right = 0.0f32;

        if (self.nr51 & 0x10) != 0 {
            left += s1;
        }
        if (self.nr51 & 0x20) != 0 {
            left += s2;
        }
        if (self.nr51 & 0x40) != 0 {
            left += s3;
        }
        if (self.nr51 & 0x80) != 0 {
            left += s4;
        }

        if (self.nr51 & 0x01) != 0 {
            right += s1;
        }
        if (self.nr51 & 0x02) != 0 {
            right += s2;
        }
        if (self.nr51 & 0x04) != 0 {
            right += s3;
        }
        if (self.nr51 & 0x08) != 0 {
            right += s4;
        }

        let vol_l = (((self.nr50 >> 4) & 0x07) + 1) as f32 / 8.0;
        let vol_r = ((self.nr50 & 0x07) + 1) as f32 / 8.0;

        let raw_l = (left / 4.0) * vol_l;
        let raw_r = (right / 4.0) * vol_r;

        // DC-blocking high-pass filter
        const HP_COEFF: f32 = 0.996;
        let out_l = raw_l - self.hp_in_l + HP_COEFF * self.hp_out_l;
        self.hp_in_l = raw_l;
        self.hp_out_l = out_l;

        let out_r = raw_r - self.hp_in_r + HP_COEFF * self.hp_out_r;
        self.hp_in_r = raw_r;
        self.hp_out_r = out_r;

        (out_l.clamp(-1.0, 1.0), out_r.clamp(-1.0, 1.0))
    }
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}
