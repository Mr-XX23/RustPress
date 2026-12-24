pub mod config;
pub mod db;
pub mod error;

use askama::Template;
use axum::Router;
use axum::extract::State;
use axum::routing::get;
use sqlx::SqlitePool;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::AppError;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    schema_phase: String,
}

pub async fn build_state(config: Config) -> Result<AppState, AppError> {
    let pool = db::connect(&config).await?;
    Ok(AppState { pool })
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn index(State(state): State<AppState>) -> Result<axum::response::Html<String>, AppError> {
    let schema_phase = db::schema_phase(&state.pool).await?;
    let html = IndexTemplate { schema_phase }
        .render()
        .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(axum::response::Html(html))
}
