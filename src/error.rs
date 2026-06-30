use axum::response::{IntoResponse, Response};
use reqwest::StatusCode;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("missing config var: {0}")]
    Config(#[from] std::env::VarError),

    #[error("bad hex balance: {0}")]
    Hex(#[from] std::num::ParseIntError),

    #[error("missing price for {0}")]
    MissingPrice(String),

    #[error("db error: {0}")]
    Db(#[from] sqlx::Error),

    #[error("read file error: {0}")]
    ReadFile(#[from] std::io::Error),

    #[error("parse toml error: {0}")]
    ParseToml(#[from] toml::de::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()).into_response()
    }
}