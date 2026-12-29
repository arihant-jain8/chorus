use opus_rs::{Application, OpusEncoder};

const FRAME: usize = 960; // samples per channel in 20ms at 48kHz

pub struct Encoder {
    inner: OpusEncoder,
    out: Vec<u8>, // reused for every packet
}

impl Encoder {
    pub fn new(channels: u16, bitrate: i32) -> Result<Self, &'static str> {
        let mut inner = OpusEncoder::new(48_000, channels as usize, Application::Audio)?;
        inner.bitrate_bps = bitrate;
        Ok(Self {
            inner,
            out: vec![0; 1500],
        })
    }

    pub fn encode(&mut self, frame: &[f32]) -> Result<Vec<u8>, &'static str> {
        let n = self.inner.encode(frame, FRAME, &mut self.out)?;
        Ok(self.out[..n].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_gets_much_smaller() {
        let mut e = Encoder::new(2, 256_000).unwrap();
        let frame: Vec<f32> = (0..1920).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();

        let packet = e.encode(&frame).unwrap();
        assert!(!packet.is_empty());
        assert!(packet.len() < 1500); // it was 7680 bytes
    }
}
