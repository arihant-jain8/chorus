use chorus::app::{Chorus, State};
use tauri::Emitter;

mod rtc;
mod server;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn set_sink_volume(index: usize, volume: f32, chorus: tauri::State<'_, Chorus>) {
    chorus.set_sink_volume(index, volume);
}

#[tauri::command]
fn set_source_volume(volume: f32, chorus: tauri::State<'_, Chorus>) {
    chorus.set_source_volume(volume);
}

#[tauri::command]
fn set_source_mute(muted: bool, chorus: tauri::State<'_, Chorus>) {
    chorus.set_source_mute(muted);
}
#[tauri::command]
fn set_sink_mute(index: usize, muted: bool, chorus: tauri::State<'_, Chorus>) {
    chorus.set_sink_mute(index, muted);
}

#[tauri::command]
fn get_state(chorus: tauri::State<'_, Chorus>) -> State {
    chorus.get_state()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (chorus, events_rx, audio_rx) = Chorus::launch(); // 1) state the engine, get handle
    let chorus_events = chorus.clone(); // clone for the announcer thread
    let chorus_server = chorus.clone(); // clone for the web server

    let (state_tx, _) = tokio::sync::broadcast::channel::<State>(16); // receiver not needed, because phone tunes later using .subscribe()
    // needed by both announcer(to send) and server(to let phones subscribe)
    let state_tx_announcer = state_tx.clone();

    let (audio_tx, _) = tokio::sync::broadcast::channel::<axum::body::Bytes>(16);
    let audio_tx_forwarder = audio_tx.clone();

    let (opus_tx, _) = tokio::sync::broadcast::channel::<axum::body::Bytes>(16);
    let opus_tx_forwarder = opus_tx.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(chorus) // hand the handle to Tauri
        .setup(move |app| {
            let handle = app.handle().clone();

            // ANNOUNCER THREAD
            std::thread::spawn(move || {
                for _ev in events_rx {
                    let state = chorus_events.get_state();
                    let _ = handle.emit("state-changed", &state);
                    let _ = state_tx_announcer.send(state); // hands it to the radio station for phones
                }
            });

            // PRETEND PHONE: prints the loudest sample about once a second
            // std::thread::spawn(move || {
            //     for (i, chunk) in audio.into_iter().enumerate() {
            //         if i % 50 == 0 {
            //             let peak = chunk.samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
            //             println!("phone peak: {peak:.3}");
            //         }
            //     }
            // });

            // FORWARDER thread: engine audio -> bytes -> every listening phone
            std::thread::spawn(move || {
                for chunk in audio_rx {
                    // Uncompressed 48 kHz audio
                    let _ = audio_tx_forwarder.send(chunk.to_bytes().into());

                    // Compressed 48 kHz audio - low delay
                    if let Some(packet) = chunk.opus {
                        // println!("opus: {} bytes", packet.len());
                        let _ = opus_tx_forwarder.send(packet.into());
                    }
                }
            });

            tauri::async_runtime::spawn(server::run_server(
                chorus_server,
                state_tx,
                audio_tx,
                opus_tx,
            ));

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            set_sink_volume,
            set_source_volume,
            get_state,
            set_source_mute,
            set_sink_mute
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
