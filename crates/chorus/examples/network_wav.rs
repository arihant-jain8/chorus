use std::sync::mpsc::sync_channel;

use chorus::network::NetworkSink;
use chorus::source::CaptureSource;
use cpal::traits::{DeviceTrait, HostTrait};

fn main() {
    let device = cpal::default_host()
        .default_output_device()
        .expect("no default output device");
    let config = device.default_output_config().expect("no config").config();
    let capacity = (config.sample_rate as usize) * (config.channels as usize) / 10;

    // 1. make a sync_channel that holds 8 chunks
    let (tx, rx) = sync_channel(8);

    // 2. create the NetworkSink: name "wav", the config's sample_rate and
    //    channels, capacity, volume 1.0, tx
    let (_sink, prod) = NetworkSink::new(
        "wav".to_string(),
        config.sample_rate,
        config.channels,
        capacity,
        1.0,
        tx,
    );

    // 3. start the capture: CaptureSource::new(&device, &config, vec![prod])
    //    add .expect("capture failed"), and store it in _source
    let _source = CaptureSource::new(&device, &config, vec![prod]).expect("capture failed");

    let spec = hound::WavSpec {
        channels: config.channels,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create("test.wav", spec).unwrap();

    let target = 48_000 * config.channels as usize * 5; // 5 seconds of audio at 48 kHz
    let mut written = 0;
    println!("Recording 5 seconds...");

    while written < target {
        // 4. receive a chunk with rx.recv().unwrap()
        let chunk = rx.recv().unwrap();

        // 5. loop over chunk.samples: writer.write_sample(s).unwrap()
        //    and add 1 to written each time
        for s in chunk.samples {
            writer.write_sample(s).unwrap();
            written += 1;
        }
    }

    writer.finalize().unwrap();
    println!("Saved test.wav");
}
