use askama::Template;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::operate;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_update.html")]
struct UpdateTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    version: String,
    latest: String,
    staged: bool,
    error: String,
    notice: String,
}

#[derive(Deserialize)]
pub struct ConfirmForm {
    csrf_token: String,
}

pub async fn health(State(state): State<AppState>) -> Result<Response, AppError> {
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    Ok((StatusCode::OK, "ok").into_response())
}

pub async fn update_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render_update(&state, &session, "", "").await
}

pub async fn download_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Form(form): axum::Form<ConfirmForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if state.update_url.trim().is_empty() {
        return render_update(
            &state,
            &session,
            "Set RUSTPRESS_UPDATE_URL to check for a release.",
            "",
        )
        .await;
    }
    let dest = operate::staged_binary(&state.data_dir);
    match operate::download_update(&state.update_url, &dest) {
        Ok(()) => {
            render_update(
                &state,
                &session,
                "",
                "Update downloaded. Stop the service, replace the binary with the staged file, then start it.",
            )
            .await
        }
        Err(AppError::Invalid(msg)) => render_update(&state, &session, &msg, "").await,
        Err(err) => Err(err),
    }
}

async fn render_update(
    state: &AppState,
    session: &users::Session,
    error: &str,
    notice: &str,
) -> Result<Response, AppError> {
    let latest = if state.update_url.trim().is_empty() {
        String::new()
    } else {
        operate::check_update(&state.update_url).unwrap_or_default()
    };
    let staged = operate::staged_binary(&state.data_dir).is_file();
    let html = UpdateTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "update",
        version: operate::VERSION.to_string(),
        latest,
        staged,
        error: error.to_string(),
        notice: notice.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub fn client_key(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        let first = forwarded.split(',').next().unwrap_or("").trim();
        if !first.is_empty() {
            return first.to_string();
        }
    }
    "local".into()
}

pub fn too_many() -> Response {
    (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response()
}
