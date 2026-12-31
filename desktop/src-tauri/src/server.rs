use axum::{
    Router,
    body::Bytes,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
    routing::get,
};
use chorus::app::{Chorus, State as EngineState};
use serde::Deserialize;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower_http::services::ServeDir;

const PORT: u16 = 7878;

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ClientCmd {
    SetSinkVolume { index: usize, volume: f32 },
    SetSinkMute { index: usize, muted: bool },
    SetSourceVolume { volume: f32 },
    SetSourceMute { muted: bool },

    RtcOffer { sdp: String },
}

#[derive(Clone)]
struct AppState {
    chorus: Chorus,
    state_tx: broadcast::Sender<EngineState>,
    audio_tx: broadcast::Sender<Bytes>,
    opus_tx: broadcast::Sender<Bytes>,
}

pub async fn run_server(
    chorus: Chorus,
    state_tx: broadcast::Sender<EngineState>,
    audio_tx: broadcast::Sender<Bytes>,
    opus_tx: broadcast::Sender<Bytes>,
) {
    str0m::crypto::from_feature_flags().install_process_default();

    let frontend_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src");

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route("/audio", get(audio_handler))
        .fallback_service(ServeDir::new(frontend_dir))
        .with_state(AppState {
            chorus,
            state_tx,
            audio_tx,
            opus_tx,
        });

    let listener = match TcpListener::bind(format!("0.0.0.0:{}", PORT)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Web server failed to start: {e}");
            return;
        }
    };

    println!("Web UI on: http://localhost:{}", PORT);

    match local_ip_address::local_ip() {
        Ok(ip) => println!("From phone (same Wi-Fi): http://{ip}:{PORT}"),
        Err(e) => {
            println!("Couldn't detect this PC's IP ({e}). Run ipconfig and use the IPv4 address")
        }
    }

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server failed to start: {e}");
    };
}

fn state_message(state: &EngineState) -> Message {
    Message::Text(
        serde_json::json!({"event": "state-changed", "payload": state})
            .to_string()
            .into(),
    )
}

async fn ws_handler(ws: WebSocketUpgrade, State(app): State<AppState>) -> Response {
    println!("Control Connected (/ws)");
    ws.on_upgrade(move |socket| {
        handle_socket(socket, app.chorus, app.state_tx.subscribe(), app.opus_tx)
    })
}

async fn audio_handler(ws: WebSocketUpgrade, State(app): State<AppState>) -> Response {
    println!("Audio Connected (/audio)");
    ws.on_upgrade(move |socket| handle_audio(socket, app.audio_tx.subscribe()))
}

async fn handle_socket(
    mut socket: WebSocket,
    chorus: Chorus,
    mut rx: broadcast::Receiver<EngineState>,
    opus_tx: broadcast::Sender<Bytes>,
) {
    if socket
        .send(state_message(&chorus.get_state()))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            // Branch 1: phone says something
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ClientCmd>(&text) {
                            Ok(cmd) => match cmd {
                                ClientCmd::SetSinkVolume {index, volume} => chorus.set_sink_volume(index, volume),
                                ClientCmd::SetSinkMute {index, muted} => chorus.set_sink_mute(index, muted),
                                ClientCmd::SetSourceVolume {volume} => chorus.set_source_volume(volume),
                                ClientCmd::SetSourceMute {muted} => chorus.set_source_mute(muted),
                                ClientCmd::RtcOffer { sdp } => {
                                    match crate::rtc::answer_offer(&sdp).await {
                                        Ok((session, answer)) => {
                                            let msg = Message::Text(serde_json::json!({"event": "rtc-answer", "payload": answer}).to_string().into());
                                            match socket.send(msg).await {
                                                Ok(_) => {
                                                    let opus_rx = opus_tx.subscribe();
                                                    tokio::spawn(async move {
                                                        if let Err(e) = crate::rtc::run(session, opus_rx).await {
                                                            eprintln!("WebRTC ended: {e}");
                                                        }
                                                    });
                                                },
                                                Err(e) => {
                                                    println!("Error sending message to socket while RTC: {e}");
                                                    break;
                                                }
                                            }
                                        },
                                        Err(e) => eprintln!("Error establishing RTC: {e}"),
                                    }
                                }
                            },
                            Err(e) => eprintln!("Bad message: {e}"),
                        }
                    },
                    Some(Ok(_)) => {}, // ping / binary ignore
                    _ => break,
                }
            }

            // Branch 2: radio says something
            res = rx.recv() => {
                match res {
                    Ok(state) => {
                        if socket.send(state_message(&state)).await.is_err() { break; } // phone is gone
                    },
                    Err(broadcast::error::RecvError::Lagged(_)) => {}, // skipped old states - fine
                    Err(broadcast::error::RecvError::Closed) => break, // station shut down (app quitting)
                }
            }
        }
    }
    println!("Phone disconnected");
}

async fn handle_audio(mut socket: WebSocket, mut rx: broadcast::Receiver<Bytes>) {
    loop {
        tokio::select! {
            // the phone never sends us anything here, but this notices when it leaves
            msg = socket.recv() => {
                match msg {
                    Some(Ok(_)) => {},
                    _ => break,
                }
            }

            res = rx.recv() => {
                match res {
                    Ok(bytes) => { // send message, break if that falls
                        if socket.send(Message::Binary(bytes)).await.is_err() { break; }
                    },
                    Err(broadcast::error::RecvError::Lagged(_)) => {}, // do nothing, skip the old audio
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}
