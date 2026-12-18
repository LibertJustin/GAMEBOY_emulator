use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

pub struct AudioOutput {
    _stream: Stream,
    producer: ringbuf::HeapProd<f32>,
    pub sample_rate: u32,
}

impl AudioOutput {
    pub fn try_new() -> Option<Self> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        // ~100ms stereo ring buffer
        let rb = HeapRb::<f32>::new((sample_rate as usize) * 2 / 5);
        let (producer, mut consumer) = rb.split();

        let err_fn = |err| eprintln!("Audio stream error: {err}");

        let stream = match sample_format {
            SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    for frame in data.chunks_mut(channels) {
                        let l = consumer.try_pop().unwrap_or(0.0);
                        let r = consumer.try_pop().unwrap_or(l);
                        if channels >= 2 {
                            frame[0] = l;
                            frame[1] = r;
                            for ch in &mut frame[2..] {
                                *ch = 0.0;
                            }
                        } else if let Some(ch0) = frame.first_mut() {
                            *ch0 = (l + r) * 0.5;
                        }
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    for frame in data.chunks_mut(channels) {
                        let l = consumer.try_pop().unwrap_or(0.0);
                        let r = consumer.try_pop().unwrap_or(l);
                        let to_i16 = |s: f32| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        if channels >= 2 {
                            frame[0] = to_i16(l);
                            frame[1] = to_i16(r);
                            for ch in &mut frame[2..] {
                                *ch = 0;
                            }
                        } else if let Some(ch0) = frame.first_mut() {
                            *ch0 = to_i16((l + r) * 0.5);
                        }
                    }
                },
                err_fn,
                None,
            ),
            _ => return None,
        }
        .ok()?;

        stream.play().ok()?;

        Some(Self {
            _stream: stream,
            producer,
            sample_rate,
        })
    }

    pub fn push_samples(&mut self, samples: &[f32]) {
        for &s in samples {
            let _ = self.producer.try_push(s);
        }
    }

    pub fn queued_len(&self) -> usize {
        self.producer.occupied_len()
    }
}
