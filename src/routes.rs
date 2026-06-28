use crate::error::AppError;
use crate::models::*;

use axum::{Json};
use axum::extract::{Path, State, Query};
use axum::response::Html;
use std::sync::{Arc, Mutex};

pub async fn portfolio(
    State(state): State<AppState>,
    Query(q): Query<PortfolioQuery>,
) -> Json<Vec<Token>> {
    let tokens = state.portfolio.lock().unwrap().clone();
    let min = q.min_usd.unwrap_or(0.0);
    let filtered: Vec<Token> = tokens
        .into_iter()
        .filter(|t| t.value_usd() > min)
        .collect();
    Json(filtered)
}

pub async fn one_token(
    State(state): State<AppState>,
    Path(symbol): Path<String>
) -> Json<Option<Token>> {
    let tokens = state.portfolio.lock().unwrap().clone();
    let found = tokens.into_iter().find(|t| t.symbol == symbol);
    Json(found)
}

pub async fn history(State(state): State<AppState>) -> Result<Json<Vec<Snapshot>>, AppError> {
    let rows = sqlx::query_as::<_, Snapshot>(
        "SELECT id, ts, total_usd FROM snapshots ORDER BY id",
    )
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(rows))
}

// frontend page (agent-owned) — served at "/", calls /portfolio and /history
pub async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub portfolio: Arc<Mutex<Vec<Token>>>,
}