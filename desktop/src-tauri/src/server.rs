use axum::{
    Router, extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    }, response::Response, routing::get,
};
use chorus::app::Chorus;
use serde::Deserialize;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ClientCmd {
    SetSinkVolume { index: usize, volume: f32 },
    SetSinkMute { index: usize, muted: bool },
    SetSourceVolume { volume: f32 },
    SetSourceMute { muted: bool },
}

async fn ws_handler(ws: WebSocketUpgrade, State(chorus): State<Chorus>) -> Response {
    println!("Establishing WebSocket");
    ws.on_upgrade(move |socket| handle_socket(socket, chorus))
}

pub async fn run_server(chorus: Chorus) {
    let frontend_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src");

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .fallback_service(ServeDir::new(frontend_dir))
        .with_state(chorus);

    let listener = match TcpListener::bind("0.0.0.0:7878").await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Web server failed to start: {e}");
            return;
        }
    };

    println!("Web UI on: http://0.0.0.0:7878");

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server failed to start: {e}");
    };
}

async fn handle_socket(mut socket: WebSocket, chorus: Chorus) {
    while let Some(Ok(msg)) = socket.recv().await {
        if let Message::Text(text) = msg {
            match serde_json::from_str::<ClientCmd>(&text) {
                Ok(cmd) => match cmd {
                    ClientCmd::SetSinkVolume {index, volume} => chorus.set_sink_volume(index, volume),
                    ClientCmd::SetSinkMute {index, muted} => chorus.set_sink_mute(index, muted),
                    ClientCmd::SetSourceVolume {volume} => chorus.set_source_volume(volume),
                    ClientCmd::SetSourceMute {muted} => chorus.set_source_mute(muted),
                }
                Err(e) => eprintln!("Bad message: {e}"),
            }
        }
    }
    println!("Phone disconnected");
}
