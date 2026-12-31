use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use ringbuf::{
    HeapProd, HeapRb,
    traits::{Consumer, Split},
};

use crate::{converter::Converter, encoder::Encoder, sink::Sink};

pub struct AudioChunk {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,     // Uncompressed (7680 bytes)
    pub opus: Option<Vec<u8>>, // Low delay (~640 bytes)
}

pub struct NetworkSink {
    name: String,
    volume: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
    dead: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    pump: Option<JoinHandle<()>>,
}

impl NetworkSink {
    pub fn new(
        name: String,
        sample_rate: u32,
        channels: u16,
        capacity: usize,
        initial_volume: f32,
        tx: SyncSender<AudioChunk>,
    ) -> (NetworkSink, HeapProd<f32>) {
        let volume = Arc::new(AtomicU32::new(initial_volume.to_bits()));
        let volume_cb = Arc::clone(&volume);
        let muted = Arc::new(AtomicBool::new(false));
        let muted_cb = Arc::clone(&muted);
        let dead = Arc::new(AtomicBool::new(false));
        let dead_cb = Arc::clone(&dead);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_cb = Arc::clone(&stop);

        let rb = HeapRb::<f32>::new(capacity);
        let (prod, mut cons) = rb.split();

        let pump = thread::spawn(move || {
            let mut scratch = vec![0.0; capacity];
            let mut converter = Converter::new(sample_rate, channels);
            let mut encoder = Encoder::new(channels, 256_000).ok();

            'pump: while !stop_cb.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(5));

                // 1. take whatever the capture has put in the ring buffer
                let n = cons.pop_slice(&mut scratch);
                if n == 0 {
                    continue;
                }

                // 2. apply volume or mute
                let vol = if muted_cb.load(Ordering::Relaxed) {
                    0.0
                } else {
                    f32::from_bits(volume_cb.load(Ordering::Relaxed))
                };

                let samples: Vec<f32> = scratch[..n].iter().map(|s| s * vol).collect();

                let chunk = AudioChunk {
                    sample_rate,
                    channels,
                    samples,
                    opus: None,
                };

                // 3. NEW: convert to 20ms pieces at 48 kHz, and send each one
                for mut out in converter.convert(&chunk) {
                    if let Some(enc) = &mut encoder {
                        out.opus = enc.encode(&out.samples).ok();
                    }
                    match tx.try_send(out) {
                        Ok(()) => {}                     // sent
                        Err(TrySendError::Full(_)) => {} // pipe is full; drop this piece
                        Err(TrySendError::Disconnected(_)) => {
                            dead_cb.store(true, Ordering::Relaxed);
                            break 'pump; // leave the while loop, not just the for
                        }
                    }
                }
            }
        });

        (
            NetworkSink {
                name,
                volume,
                muted,
                dead,
                stop,
                pump: Some(pump),
            },
            prod,
        )
    }
}

impl Sink for NetworkSink {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_volume(&self, v: f32) {
        self.volume.store(v.to_bits(), Ordering::Relaxed);
    }

    fn get_volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    fn set_mute(&self, m: bool) {
        self.muted.store(m, Ordering::Relaxed);
    }

    fn is_dead(&self) -> bool {
        self.dead.load(Ordering::Relaxed)
    }

    fn is_hardware(&self) -> bool {
        false
    }
}

impl Drop for NetworkSink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.pump.take() {
            let _ = handle.join();
        }
    }
}

impl AudioChunk {
    /// Layout: sample_rate(u32), channels (u32), then f32 samples, all little-endian
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.samples.len() * 4);

        out.extend_from_slice(&self.sample_rate.to_le_bytes()); // bytes 0-3
        out.extend_from_slice(&(self.channels as u32).to_le_bytes()); // bytes 4 - 7

        for s in &self.samples {
            out.extend_from_slice(&s.to_le_bytes());
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ringbuf::traits::Producer;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn volume_is_applied() {
        let (tx, rx) = sync_channel(8);
        let (_sink, mut prod) = NetworkSink::new("test".to_string(), 48_000, 2, 4096, 0.5, tx);

        prod.push_slice(&[1.0; 1920]); // exactly 20 ms

        let chunk = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(chunk.samples, vec![0.5; 1920]);
    }

    #[test]
    fn output_is_always_48k() {
        let (tx, rx) = sync_channel(8);
        let (_sink, mut prod) = NetworkSink::new("test".to_string(), 384_000, 2, 76_800, 1.0, tx);

        prod.push_slice(&[0.0; 15_360]); // 20 ms at 384 kHz

        let chunk = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(chunk.sample_rate, 48_000);
        assert_eq!(chunk.samples.len(), 1920);
    }

    #[test]
    fn chunk_to_bytes() {
        let chunk = AudioChunk {
            sample_rate: 48000,
            channels: 2,
            samples: vec![0.5, -0.25],
            opus: None,
        };
        let bytes = chunk.to_bytes();

        assert_eq!(bytes.len(), 16); // 8 header bytes + 2 samples × 4
        assert_eq!(bytes[0..4], 48000_u32.to_le_bytes());
        assert_eq!(bytes[4..8], 2_u32.to_le_bytes());
        assert_eq!(bytes[8..12], 0.5_f32.to_le_bytes());
        assert_eq!(bytes[12..16], (-0.25_f32).to_le_bytes());
    }
}
