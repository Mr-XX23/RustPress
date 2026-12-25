use askama::Template;
use axum::extract::{Form, Query, State};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::resets;
use crate::routes::see_other;

const REQUEST_DONE: &str = "If that email is registered, a reset link is on its way.";

#[derive(Template)]
#[template(path = "reset_request.html")]
struct RequestTemplate {
    error: String,
    done: String,
}

#[derive(Template)]
#[template(path = "reset_confirm.html")]
struct ConfirmTemplate {
    token: String,
    error: String,
}

#[derive(Deserialize)]
pub struct RequestForm {
    email: String,
}

#[derive(Deserialize)]
pub struct ConfirmQuery {
    token: String,
}

#[derive(Deserialize)]
pub struct ConfirmForm {
    token: String,
    password: String,
    password_confirm: String,
}

pub async fn get_request() -> Result<Response, AppError> {
    render_request("", "")
}

pub async fn post_request(
    State(state): State<AppState>,
    Form(form): Form<RequestForm>,
) -> Result<Response, AppError> {
    if let Err(err) = resets::request(&state.pool, &state.public_url, &form.email).await {
        tracing::error!(error = %err, "password reset mail failed");
    }
    render_request("", REQUEST_DONE)
}

pub async fn get_confirm(
    State(state): State<AppState>,
    Query(query): Query<ConfirmQuery>,
) -> Result<Response, AppError> {
    if !resets::token_ok(&state.pool, &query.token).await? {
        return render_request("This reset link is invalid or has expired.", "");
    }
    render_confirm(&query.token, "")
}

pub async fn post_confirm(
    State(state): State<AppState>,
    Form(form): Form<ConfirmForm>,
) -> Result<Response, AppError> {
    match resets::consume(
        &state.pool,
        &form.token,
        &form.password,
        &form.password_confirm,
    )
    .await
    {
        Ok(()) => Ok(see_other("/admin/login")),
        Err(AppError::Invalid(msg)) => {
            if resets::token_ok(&state.pool, &form.token).await? {
                render_confirm(&form.token, &msg)
            } else {
                render_request(&msg, "")
            }
        }
        Err(err) => Err(err),
    }
}

fn render_request(error: &str, done: &str) -> Result<Response, AppError> {
    let html = RequestTemplate {
        error: error.to_string(),
        done: done.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn render_confirm(token: &str, error: &str) -> Result<Response, AppError> {
    let html = ConfirmTemplate {
        token: token.to_string(),
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
