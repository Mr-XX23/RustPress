use askama::Template;
use axum::extract::{Form, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::settings::{self, SmtpForm};
use crate::users;

#[derive(Template)]
#[template(path = "admin_settings.html")]
struct SettingsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    site_title: String,
    site_tagline: String,
    locale: String,
    footer_widget: String,
    permalink_style: String,
    smtp_host: String,
    smtp_port: String,
    smtp_username: String,
    smtp_from: String,
    smtp_from_env: bool,
    error: String,
    saved: bool,
}

#[derive(Deserialize)]
pub struct SettingsForm {
    csrf_token: String,
    site_title: String,
    site_tagline: String,
    #[serde(default)]
    locale: String,
    #[serde(default)]
    footer_widget: String,
    #[serde(default)]
    permalink_style: String,
    #[serde(default)]
    smtp_host: String,
    #[serde(default)]
    smtp_port: String,
    #[serde(default)]
    smtp_username: String,
    #[serde(default)]
    smtp_password: String,
    #[serde(default)]
    smtp_from: String,
}

pub async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render(
        &state,
        session.user.login,
        session.csrf_token,
        String::new(),
        false,
    )
    .await
}

pub async fn post_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<SettingsForm>,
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
    let locale = if form.locale.is_empty() {
        "en"
    } else {
        form.locale.as_str()
    };
    let smtp = SmtpForm {
        host: form.smtp_host.clone(),
        port: form.smtp_port.clone(),
        username: form.smtp_username.clone(),
        password: form.smtp_password.clone(),
        from: form.smtp_from.clone(),
    };
    let permalink_style = if form.permalink_style.is_empty() {
        settings::permalink_style(&state.pool).await?
    } else {
        form.permalink_style.clone()
    };
    match settings::save(
        &state.pool,
        &form.site_title,
        &form.site_tagline,
        locale,
        &form.footer_widget,
        &permalink_style,
        &smtp,
    )
    .await
    {
        Ok(_) => {
            render(
                &state,
                session.user.login,
                session.csrf_token,
                String::new(),
                true,
            )
            .await
        }
        Err(AppError::Invalid(msg)) => {
            let html = SettingsTemplate {
                login: session.user.login,
                csrf_token: session.csrf_token,
                nav: "settings",
                site_title: form.site_title,
                site_tagline: form.site_tagline,
                locale: form.locale,
                footer_widget: form.footer_widget,
                permalink_style: form.permalink_style,
                smtp_host: form.smtp_host,
                smtp_port: form.smtp_port,
                smtp_username: form.smtp_username,
                smtp_from: form.smtp_from,
                smtp_from_env: settings::mail(&state.pool).await?.from_env,
                error: msg,
                saved: false,
            }
            .render()
            .map_err(|e| AppError::Template(e.to_string()))?;
            Ok(Html(html).into_response())
        }
        Err(err) => Err(err),
    }
}

async fn render(
    state: &AppState,
    login: String,
    csrf_token: String,
    error: String,
    saved: bool,
) -> Result<Response, AppError> {
    let site = settings::load(&state.pool).await?;
    let mail = settings::mail(&state.pool).await?;
    let smtp_port = if mail.port == 587 && mail.host.is_empty() {
        String::new()
    } else {
        mail.port.to_string()
    };
    let html = SettingsTemplate {
        login,
        csrf_token,
        nav: "settings",
        site_title: site.title,
        site_tagline: site.tagline,
        locale: settings::locale(&state.pool).await?,
        footer_widget: settings::footer_widget(&state.pool).await?,
        permalink_style: settings::permalink_style(&state.pool).await?,
        smtp_host: mail.host,
        smtp_port,
        smtp_username: mail.username,
        smtp_from: mail.from,
        smtp_from_env: mail.from_env,
        error,
        saved,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
