mod config;
mod error;
mod fetch;
mod models;
mod routes;
use config::*;
use fetch::*;
use models::*;
use routes::*;

use axum::{Router, routing::get};
use std::sync::{Arc, Mutex};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let config = Config::from_env().expect("failed to load config from env");

    let pool = sqlx::SqlitePool::connect("sqlite:portfolio.db?mode=rwc")
        .await
        .expect("failed to open sqlite db");

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS snapshots (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            ts          TEXT NOT NULL,
            total_usd   REAL NOT NULL
        )",
    )
        .execute(&pool)
        .await
        .expect("failed to create table snapshots");

    let client = reqwest::Client::builder()
        .user_agent("crypto-dash")
        .build()
        .expect("failed to create client");

    let cache = Arc::new(Mutex::new(Vec::<Token>::new()));

    let snap_pool = pool.clone();
    let snap_client = client.clone();
    let snap_cache = cache.clone();
    let snap_config = config.clone();

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(tokio::time::Duration::from_secs(300));
        loop {
            ticker.tick().await;
            let tokens = match build_portfolio(&snap_client, &snap_config).await {
                Ok(t) => t,
                Err(e) => {
                    tracing::error!("snapshot fetch failed: {e}");
                    continue;
                }
            };
            let total: f64 = total_usd(&tokens);

            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .to_string();

            let _ = sqlx::query("INSERT INTO snapshots (ts, total_usd) VALUES (?, ?)")
                .bind(ts)
                .bind(total)
                .execute(&snap_pool)
                .await;

            *snap_cache.lock().unwrap() = tokens;

            tracing::info!("snapshot saved: ${total:.2}");
        }
    });

    let state = AppState { pool, portfolio: cache };
    
    let app = Router::new()
        .route("/portfolio", get(portfolio))
        .route("/portfolio/{symbol}", get(one_token))
        .route("/history", get(history))
        .route("/", get(index))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.expect("failed to bind 127.0.0.1:3000");
    tracing::info!("listening on http://127.0.0.1:3000");
    axum::serve(listener, app).await.expect("failed start serve");
}
