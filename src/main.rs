mod config;
mod error;
mod fetch;
mod models;
mod projection;
mod routes;
use config::*;
use fetch::*;
use models::*;
use routes::*;

use axum::{Router, routing::get};
use std::{collections::HashMap, sync::{Arc, Mutex}};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let config = Config::from_env().expect("failed to load config from env");
    let projection_config = ProjectionConfig::from_path("projection.toml").expect("failed to build projection");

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
    let sources = make_sources(&config).expect("fauked to build sources");
    let price_ids: Vec<String> = sources
        .iter()
        .map(|s| s.price_ids())
        .flatten()
        .collect();

    let snap_pool = pool.clone();
    let snap_client = client.clone();
    let snap_cache = cache.clone();

    tokio::spawn(async move {
        let mut cached_prices: HashMap<String, Price> = HashMap::new();
        let mut ticker = tokio::time::interval(tokio::time::Duration::from_secs(300));
        loop {
            ticker.tick().await;
            let prices = match fetch_prices(&snap_client, &price_ids).await {
                Ok(p) => {
                    cached_prices = p.clone();
                    p
                },
                Err(e) => {
                    tracing::warn!("price fetch failed, using cached: {e}");
                    if cached_prices.is_empty() {
                        continue;
                    }
                    cached_prices.clone()
                },
            };
            let tokens = match build_portfolio(&snap_client, &sources, &prices).await {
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

            if let Err(e) = sqlx::query("INSERT INTO snapshots (ts, total_usd) VALUES (?, ?);")
                .bind(ts)
                .bind(total)
                .execute(&snap_pool)
                .await {
                    tracing::error!("failed to insert snapshot: {e}");
                }

            if let Err(e) = sqlx::query("
            DELETE FROM snapshots
            WHERE id NOT IN (
                SELECT id FROM snapshots ORDER BY id DESC LIMIT 500
            )")
                .execute(&snap_pool)
                .await {
                    tracing::error!("failed to prube snapshots: {e}")
                }

            *snap_cache.lock().unwrap() = tokens;

            tracing::info!("snapshot saved: ${total:.2}");
        }
    });

    let state = AppState { pool, portfolio: cache, projection: projection_config };
    
    let app = Router::new()
        .route("/portfolio", get(portfolio))
        .route("/portfolio/{symbol}", get(one_token))
        .route("/history", get(history))
        .route("/allocation", get(allocation))
        .route("/allocation/future", get(allocation_future))
        .route("/projection", get(projection_h))
        .route("/", get(index))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.expect("failed to bind 127.0.0.1:3000");
    tracing::info!("listening on http://127.0.0.1:3000");
    axum::serve(listener, app).await.expect("failed start serve");
}
