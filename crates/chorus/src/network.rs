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

use crate::sink::Sink;

pub struct AudioChunk {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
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
            // 1. keep the handle
            let mut scratch = vec![0.0; capacity];

            while !stop_cb.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(20));

                let n = cons.pop_slice(&mut scratch);

                if n == 0 {
                    continue;
                }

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
                };

                // trying to send the chunks over the thread using tx
                match tx.try_send(chunk) {
                    Ok(()) => {}                     // sent
                    Err(TrySendError::Full(_)) => {} // pipe is full; drop this chunk
                    Err(TrySendError::Disconnected(_)) => {
                        dead_cb.store(true, Ordering::Relaxed);
                        break;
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

#[cfg(test)]
mod tests {
    use super::*;
    use ringbuf::traits::Producer;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn volume_is_applied() {
        let (tx, rx) = sync_channel(8);

        let (_sink, mut prod) = NetworkSink::new("test".to_string(), 48000, 2, 1024, 0.5, tx);

        prod.push_slice(&[1.0, -0.5, 0.25, 0.0]);

        let chunk = rx.recv_timeout(Duration::from_secs(1)).unwrap();

        assert_eq!(chunk.sample_rate, 48000);
        assert_eq!(chunk.channels, 2);
        assert_eq!(chunk.samples, &[0.5, -0.25, 0.125, 0.0]);
    }
}
