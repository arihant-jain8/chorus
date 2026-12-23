use chorus::app::{Chorus, State};
use tauri::Emitter;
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
    let (chorus, events) = Chorus::launch(); // 1) state the engine, get handle
    let chorus_events = chorus.clone(); // clone for the announcer thread
    let chorus_server = chorus.clone(); // clone for the web server

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(chorus) // hand the handle to Tauri
        .setup(move |app| {
            let handle = app.handle().clone();

            // ANNOUNCER thread
            std::thread::spawn(move || {
                for _ev in events {
                    let _ = handle.emit("state-changed", chorus_events.get_state());
                }
            });

            tauri::async_runtime::spawn(server::run_server(chorus_server));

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
