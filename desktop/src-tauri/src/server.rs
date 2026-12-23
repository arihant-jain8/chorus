use axum::Router;
use tower_http::services::ServeDir;
use tokio::net::TcpListener;

pub async fn run_server() {
    let frontend_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../src");

    let app = Router::new().fallback_service(ServeDir::new(frontend_dir));

    let listener = match TcpListener::bind("0.0.0.0:7878").await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Web server failed to start: {e}");
            return;
        },
    };

    println!("Web UI on: http://0.0.0.0:7878");

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server failed to start: {e}");
    };
}