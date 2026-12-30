use crate::framer::Framer;
use crate::network::AudioChunk;
use crate::resampler::To48k;

/// Chunks at any rate in, exact 20ms chunks at 48kHz out
pub struct Converter {
    sample_rate: u32, // what framer and resampler are set up for
    channels: u16,
    framer: Framer,
    resampler: To48k,
}

impl Converter {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let resampler = To48k::new(sample_rate, channels);
        let framer = Framer::new(resampler.frame_len());
        Converter {
            sample_rate,
            channels,
            framer,
            resampler,
        }
    }

    pub fn convert(&mut self, chunk: &AudioChunk) -> Vec<AudioChunk> {
        // if chunks's sample_rate or channels are different from ours
        // replace ourselves with a new Converter
        if chunk.sample_rate != self.sample_rate || self.channels != chunk.channels {
            *self = Self::new(chunk.sample_rate, chunk.channels);
        }

        self.framer.push(&chunk.samples);

        let mut out = Vec::new();

        // while there is a full frame, resample it and push an
        // AudioChunk { sample_rate: 48_000, channels, samples} into out
        while let Some(frame) = self.framer.pop_frame() {
            let samples = self.resampler.process(&frame);
            out.push(AudioChunk {
                sample_rate: 48_000,
                channels: self.channels,
                samples,
                opus: None,
            });
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn silence(sample_rate: u32, numbers: usize) -> AudioChunk {
        AudioChunk {
            sample_rate,
            channels: 2,
            samples: vec![0.0; numbers],
            opus: None,
        }
    }

    #[test]
    fn survives_a_rate_change() {
        let mut c = Converter::new(384_000, 2);

        for chunk in [silence(384_000, 15_360), silence(48_000, 1_920)] {
            let out = c.convert(&chunk);
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].sample_rate, 48_000);
            assert_eq!(out[0].samples.len(), 1_920);
        }
    }
}
