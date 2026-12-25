use askama::Template;
use axum::extract::{Form, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::auth;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::totp;
use crate::users;

#[derive(Template)]
#[template(path = "admin_security.html")]
struct SecurityTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    totp_on: bool,
    pending_secret: String,
    provisioning_uri: String,
    error: String,
    notice: String,
}

#[derive(Deserialize)]
pub struct SetupForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct ConfirmForm {
    csrf_token: String,
    code: String,
}

#[derive(Deserialize)]
pub struct DisableForm {
    csrf_token: String,
    password: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render(&state, &session, "", "", "").await
}

pub async fn begin_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<SetupForm>,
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
    if users::totp_enabled(&state.pool, session.user.id).await? {
        return render(
            &state,
            &session,
            "",
            "Two-factor sign-in is already enabled.",
            "",
        )
        .await;
    }
    let secret = totp::generate_secret()?;
    users::set_totp_secret(&state.pool, session.user.id, &secret).await?;
    render(
        &state,
        &session,
        "",
        "",
        "Add this secret to your authenticator app, then enter a code to confirm.",
    )
    .await
}

pub async fn confirm_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ConfirmForm>,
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
    let Some(secret) = users::totp_secret(&state.pool, session.user.id).await? else {
        return render(&state, &session, "Start setup first.", "", "").await;
    };
    if users::totp_enabled(&state.pool, session.user.id).await? {
        return render(
            &state,
            &session,
            "",
            "",
            "Two-factor sign-in is already on.",
        )
        .await;
    }
    if !totp::verify_code(&secret, form.code.trim())? {
        return render(&state, &session, &secret, "That code did not match.", "").await;
    }
    users::enable_totp(&state.pool, session.user.id).await?;
    render(
        &state,
        &session,
        "",
        "",
        "Two-factor sign-in is now required for this account.",
    )
    .await
}

pub async fn disable(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<DisableForm>,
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
    let found = users::find_by_login(&state.pool, &session.user.login).await?;
    let Some((_, password_hash)) = found else {
        return Ok(forbidden());
    };
    if !auth::verify_password(&form.password, &password_hash) {
        return render(&state, &session, "", "Password did not match.", "").await;
    }
    users::disable_totp(&state.pool, session.user.id).await?;
    render(
        &state,
        &session,
        "",
        "",
        "Two-factor sign-in has been turned off.",
    )
    .await
}

async fn render(
    state: &AppState,
    session: &users::Session,
    pending_override: &str,
    error: &str,
    notice: &str,
) -> Result<Response, AppError> {
    let totp_on = users::totp_enabled(&state.pool, session.user.id).await?;
    let pending_secret = if pending_override.is_empty() {
        if totp_on {
            String::new()
        } else {
            users::totp_secret(&state.pool, session.user.id)
                .await?
                .unwrap_or_default()
        }
    } else {
        pending_override.to_string()
    };
    let provisioning_uri = if pending_secret.is_empty() {
        String::new()
    } else {
        totp::provisioning_uri(&pending_secret, &session.user.login)
    };
    let html = SecurityTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "security",
        totp_on,
        pending_secret,
        provisioning_uri,
        error: error.to_string(),
        notice: notice.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
