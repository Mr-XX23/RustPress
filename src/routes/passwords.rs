use askama::Template;
use axum::extract::{Form, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::app_passwords::{self, AppPassword};
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

#[derive(Template)]
#[template(path = "admin_passwords.html")]
struct PasswordsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    items: Vec<AppPassword>,
    created: String,
    error: String,
}

#[derive(Deserialize)]
pub struct CreateForm {
    csrf_token: String,
    name: String,
}

#[derive(Deserialize)]
pub struct RevokeForm {
    csrf_token: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    render(
        &state,
        &session.user.login,
        session.user.id,
        &session.csrf_token,
        "",
        "",
    )
    .await
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CreateForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match app_passwords::create(&state.pool, session.user.id, &form.name).await {
        Ok(secret) => {
            render(
                &state,
                &session.user.login,
                session.user.id,
                &session.csrf_token,
                &secret,
                "",
            )
            .await
        }
        Err(AppError::Invalid(msg)) => {
            render(
                &state,
                &session.user.login,
                session.user.id,
                &session.csrf_token,
                "",
                &msg,
            )
            .await
        }
        Err(err) => Err(err),
    }
}

pub async fn revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<RevokeForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    app_passwords::revoke(&state.pool, session.user.id, id).await?;
    Ok(see_other("/admin/passwords"))
}

async fn render(
    state: &AppState,
    login: &str,
    user_id: i64,
    csrf_token: &str,
    created: &str,
    error: &str,
) -> Result<Response, AppError> {
    let html = PasswordsTemplate {
        login: login.to_string(),
        csrf_token: csrf_token.to_string(),
        nav: "passwords",
        items: app_passwords::list(&state.pool, user_id).await?,
        created: created.to_string(),
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
