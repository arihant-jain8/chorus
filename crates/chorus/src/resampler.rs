use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

pub struct To48k {
    inner: Option<Fft<f32>>, // None = already 48kHz, nothing to do
    channels: usize,
    frames_in: usize, //samples per channel in 20ms
}

impl To48k {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let channels = channels as usize;
        let frames_in = sample_rate as usize / 50;

        let inner = if sample_rate == 48_000 {
            None
        } else {
            Some(
                Fft::new(
                    sample_rate as usize,
                    48_000,
                    frames_in,
                    channels,
                    FixedSync::Both,
                )
                .expect("bad resampler settings"),
            )
        };

        To48k {
            inner,
            channels,
            frames_in,
        }
    }

    /// How many numbers `process` needs each time (the Framer's frame_len)
    pub fn frame_len(&self) -> usize {
        self.frames_in * self.channels
    }

    /// 20 ms in, 20 ms out, always at 48 kHz
    pub fn process(&mut self, frame: &[f32]) -> Vec<f32> {
        let Some(inner) = &mut self.inner else {
            return frame.to_vec(); // already 48 kHz
        };
        let input = InterleavedSlice::new(frame, self.channels, self.frames_in)
            .expect("frame has the wrong size");

        inner
            .process(&input, None)
            .expect("resampling failed")
            .take_data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_ms_always_becomes_1920_numbers() {
        for rate in [384_000, 96_000, 48_000, 44_100] {
            let mut r = To48k::new(rate, 2);
            let silence = vec![0.0; r.frame_len()];
            assert_eq!(r.process(&silence).len(), 1920, "at {rate} Hz");
        }
    }
}
