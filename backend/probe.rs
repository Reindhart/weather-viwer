// Minimal server to tell a platform problem from an app problem (built by Dockerfile.probe).
use axum::{Router, routing::get};
use std::env;

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { "Weather Backend OK" }))
        .route("/health", get(|| async { "healthy" }));

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let addr = format!("0.0.0.0:{port}");

    println!("Servidor escuchando en {addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
