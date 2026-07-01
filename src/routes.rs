use crate::error::AppError;
use crate::projection::*;
use crate::{models::*};

use axum::{Json};
use axum::extract::{Path, State, Query};
use axum::response::Html;
use std::collections::HashMap;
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

pub async fn allocation(State(state): State<AppState>) -> Result<Json<AllocationResponse>, AppError> {
    let tokens = state.portfolio.lock().unwrap().clone();

    tokens_to_allocation_response(tokens)
}

fn tokens_to_allocation_response(tokens: Vec<Token>) -> Result<Json<AllocationResponse>, AppError> {
    let mut total_usd: f64 = 0.0;
    let mut by_chain = HashMap::new();
    let mut by_category =  HashMap::new();
    let mut by_deployment =  HashMap::new();
    for t in tokens {
        let value =  t.value_usd();
        total_usd += value;
        *by_chain.entry(format!("{:?}", t.chain)).or_insert(0.0) += value;
        *by_category.entry(format!("{:?}", t.category)).or_insert(0.0) += value;
        *by_deployment.entry(format!("{:?}", t.deployed)).or_insert(0.0) += value;
    }
    let group = |grouped: HashMap<String, f64>| {
        grouped
        .into_iter()
        .map(|(name, value_usd)| AllocationGroup { name, value_usd, pct: value_usd / total_usd})
        .collect::<Vec<AllocationGroup>>()
    };

    let by_chain = group(by_chain);
    let by_category = group(by_category);
    let by_deployment = group(by_deployment);

    Ok(Json(AllocationResponse { by_chain, by_category, by_deployment }))
}

pub async fn projection_h(
    State(state): State<AppState>,
    Query(q): Query<ProjectionQuery>,
) -> Result<Json<Vec<MonthlyPoint>>, AppError> {
    let tokens = state.portfolio.lock().unwrap().clone();
    let result = project(&tokens, &state.projection, q.years.unwrap_or(10) * 12);
    Ok(Json(result))
}

pub async fn allocation_future(
    State(state): State<AppState>,
    Query(q): Query<ProjectionQuery>,
) -> Result<Json<AllocationResponse>, AppError> {
    let tokens = project_tokens(
        &state.portfolio.lock().unwrap().clone(),
        &state.projection,
        q.years.unwrap_or(5) * 12
    );

    tokens_to_allocation_response(tokens)
}

// frontend page (agent-owned) — served at "/", calls /portfolio and /history
pub async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub portfolio: Arc<Mutex<Vec<Token>>>,
    pub projection: ProjectionConfig,
}