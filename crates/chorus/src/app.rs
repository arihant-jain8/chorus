use std::error::Error;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::network::AudioChunk;
use crate::router::Router;

use cpal::Device;
use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;
use volumecontrol::AudioDevice;

#[derive(Clone, Debug, Serialize)]
pub struct DeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SinkState {
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub running: bool,

    pub source_name: String,
    pub source_volume: f32,
    pub source_muted: bool,

    pub devices: Vec<DeviceInfo>,
    pub sinks: Vec<SinkState>,
}

// Instructions from audience to DJ
pub enum Command {
    SetSinkVolume { index: usize, volume: f32 },
    SetSourceVolume(f32),
    SetSinkMute { index: usize, muted: bool },
    SetSourceMute(bool),
}

// Announcements from DJ
pub enum Event {
    StateChanged,
}

#[derive(Clone)]
pub struct Chorus {
    tx: Sender<Command>,
    state: Arc<Mutex<State>>,
}

fn build(
    state: &Arc<Mutex<State>>,
    network: &SyncSender<AudioChunk>,
) -> Result<(Router, String), Box<dyn Error>> {
    let host = cpal::default_host();

    let source_device = host
        .default_output_device()
        .ok_or("No default output device")?;
    let source_config = source_device.default_output_config()?.config();
    let source_name = source_device.to_string();

    let all_outputs: Vec<Device> = host.output_devices()?.collect();
    let device_list: Vec<DeviceInfo> = all_outputs
        .iter()
        .map(|d| DeviceInfo {
            name: d.to_string(),
            is_default: d.to_string() == source_name,
        })
        .collect();
    let sink_specs: Vec<(Device, f32)> = all_outputs
        .into_iter()
        .filter(|d| d.to_string() != source_name && !d.to_string().contains("Hands-Free"))
        .map(|d| (d, 0.5))
        .collect();

    let capacity = (source_config.sample_rate as usize) * (source_config.channels as usize) / 10; // creating a capacity for 100ms of buffer

    let router = Router::new(
        &source_device,
        &source_config,
        sink_specs,
        capacity,
        Some(network.clone()),
    )?;

    println!("\nRouter Started\nDefault(source) : {}", source_name);
    // Setting all the sink device's volume to 100 default
    for (i, sink) in router.sinks().iter().enumerate() {
        if !sink.is_hardware() {
            continue;
        }
        match AudioDevice::from_name(sink.name()) {
            Ok(dev) => match dev.set_vol(100) {
                Ok(()) => println!("{}: {}", i, sink.name()),
                Err(e) => eprintln!("couldn't set volume for {}: {}", sink.name(), e),
            },
            Err(e) => eprintln!("no endpoint match for {}: {}", sink.name(), e),
        }
    }

    // (3) seed the whiteboard
    {
        let mut s = state.lock().unwrap();
        s.running = true;

        s.source_name = source_name.clone();
        s.source_volume = AudioDevice::from_default()
            .and_then(|d| d.get_vol())
            .map(|v| v as f32 / 100.0)
            .unwrap_or(1.0);
        s.source_muted = false;

        s.devices = device_list;
        s.sinks = router
            .sinks()
            .iter()
            .map(|sink| SinkState {
                name: sink.name().to_string(),
                volume: sink.get_volume(),
                muted: false,
            })
            .collect();
    }

    Ok((router, source_name))
}

impl Chorus {
    pub fn launch() -> (Self, Receiver<Event>, Receiver<AudioChunk>) {
        // (1) OUTSIDE the thread - make the slot + whiteboard
        let (tx, rx) = channel::<Command>(); // channel to receive msgs from the ui
        let (event_tx, event_rx) = channel::<Event>(); // channel to send msgs to ui
        let (audio_tx, audio_rx) = sync_channel::<AudioChunk>(8);
        let state = Arc::new(Mutex::new(State::default()));
        let state_thread = Arc::clone(&state);

        std::thread::spawn(move || {
            // (2) build the booth: the thread owns ALL the cpal stuff
            let (mut router, mut source_name) = match build(&state_thread, &audio_tx) {
                Ok((r, source)) => {
                    let _ = event_tx.send(Event::StateChanged);
                    (Some(r), source)
                }
                Err(e) => {
                    eprintln!("Initial build failed, retrying every 1s: {e}");
                    (None, String::new())
                }
            };

            let mut last_tick = Instant::now();

            loop {
                // (4) DJ loop - handle cards forever
                match rx.recv_timeout(Duration::from_secs(1)) {
                    Ok(Command::SetSinkVolume { index, volume }) => {
                        if let Some(r) = &router {
                            r.set_sink_volume(index, volume); // change the actual audio of the device
                            {
                                let mut s = state_thread.lock().unwrap(); // update the whiteboard
                                if let Some(sink) = s.sinks.get_mut(index) {
                                    sink.volume = volume.clamp(0.0, 1.0);
                                }
                            }
                            let _ = event_tx.send(Event::StateChanged);
                        }
                    }

                    Ok(Command::SetSourceVolume(volume)) => {
                        if let Some(r) = &router {
                            match r.set_source_volume(volume) {
                                Ok(()) => {
                                    state_thread.lock().unwrap().source_volume =
                                        volume.clamp(0.0, 1.0);
                                    let _ = event_tx.send(Event::StateChanged);
                                }
                                Err(e) => eprintln!("source volume error: {}", e),
                            }
                        }
                    }

                    Ok(Command::SetSourceMute(muted)) => {
                        if let Some(r) = &router {
                            match r.set_source_mute(muted) {
                                Ok(()) => {
                                    state_thread.lock().unwrap().source_muted = muted;
                                    let _ = event_tx.send(Event::StateChanged);
                                }
                                Err(e) => eprintln!("source mute error: {}", e),
                            };
                        }
                    }

                    Ok(Command::SetSinkMute { index, muted }) => {
                        if let Some(r) = &router {
                            r.set_sink_mute(index, muted);
                            {
                                let mut s = state_thread.lock().unwrap();
                                if let Some(sink) = s.sinks.get_mut(index) {
                                    sink.muted = muted;
                                }
                            }
                            let _ = event_tx.send(Event::StateChanged);
                        }
                    }

                    // 1s passed with no card - did the default change?
                    Err(RecvTimeoutError::Timeout) => {}

                    Err(RecvTimeoutError::Disconnected) => break,
                }

                if last_tick.elapsed() >= Duration::from_secs(1) {
                    // sweep sinks that have disconnected
                    if let Some(r) = &mut router {
                        let removed = r.remove_dead_sink();
                        if !removed.is_empty() {
                            {
                                let mut s = state_thread.lock().unwrap();
                                let mut i = 0;
                                {
                                    s.sinks.retain(|_| {
                                        let keep = !removed.contains(&i);
                                        i += 1;
                                        keep
                                    });
                                }
                            }
                            let _ = event_tx.send(Event::StateChanged);
                        }
                    }

                    // Check for default device change
                    let curr = cpal::default_host()
                        .default_output_device()
                        .map(|d| d.to_string());
                    let needs_rebuild = router.is_none()
                        || curr.as_deref() != Some(&source_name)
                        || router.as_ref().is_some_and(|r| r.source_is_dead());

                    if needs_rebuild {
                        println!("(re)Building router for: {:?}", curr);
                        match build(&state_thread, &audio_tx) {
                            Ok((new_router, new_source_name)) => {
                                router = Some(new_router);
                                source_name = new_source_name;
                                // Sending device changed singal to Webview
                                let _ = event_tx.send(Event::StateChanged);
                            }
                            Err(e) => eprintln!("build failed, retrying every 1s: {e}"),
                        }
                    }

                    // Poll the OS volume/mute
                    if router.is_some() {
                        if let Ok(dev) = AudioDevice::from_default() {
                            if let (Ok(os_vol), Ok(os_muted)) = (dev.get_vol(), dev.is_mute()) {
                                let changed = {
                                    let mut s = state_thread.lock().unwrap();
                                    let state_pct = (s.source_volume * 100.0).round() as u8;
                                    if state_pct != os_vol || s.source_muted != os_muted {
                                        s.source_volume = os_vol as f32 / 100.0;
                                        s.source_muted = os_muted;
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if changed {
                                    let _ = event_tx.send(Event::StateChanged);
                                }
                            }
                        }
                    }

                    last_tick = Instant::now();
                }
            }
        });

        (Chorus { tx, state }, event_rx, audio_rx) // event_rx is read by ui
    }

    // --------- Functions to send UI messages inside the audio thread loop ---------
    pub fn get_state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    // handler functions (to send the command to router object)
    pub fn set_sink_volume(&self, index: usize, volume: f32) {
        let _ = self.tx.send(Command::SetSinkVolume { index, volume });
    }

    pub fn set_source_volume(&self, volume: f32) {
        let _ = self.tx.send(Command::SetSourceVolume(volume));
    }

    pub fn set_source_mute(&self, muted: bool) {
        let _ = self.tx.send(Command::SetSourceMute(muted));
    }

    pub fn set_sink_mute(&self, index: usize, muted: bool) {
        let _ = self.tx.send(Command::SetSinkMute { index, muted });
    }
}
