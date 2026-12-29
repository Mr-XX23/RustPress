use askama::Template;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::themes::{self, Customizer, ThemeInfo};
use crate::users;

#[derive(Template)]
#[template(path = "admin_themes.html")]
struct ThemesTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    themes: Vec<ThemeInfo>,
    customizer: Customizer,
    error: String,
    saved: bool,
}

#[derive(Deserialize)]
pub struct ThemeForm {
    csrf_token: String,
    theme: String,
}

#[derive(Deserialize)]
pub struct CustomizerForm {
    csrf_token: String,
    #[serde(default)]
    accent_color: String,
    #[serde(default)]
    bg_color: String,
    #[serde(default)]
    text_color: String,
    #[serde(default)]
    font_family: String,
    #[serde(default)]
    max_width: String,
    #[serde(default)]
    custom_css: String,
    #[serde(default)]
    reset: String,
}

pub async fn css(State(state): State<AppState>) -> Result<Response, AppError> {
    let css = themes::stylesheet(&state.pool, &state.themes_dir).await?;
    Ok(([(header::CONTENT_TYPE, "text/css; charset=utf-8")], css).into_response())
}

pub async fn get_themes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render(&state, session.user.login, session.csrf_token, "", false).await
}

pub async fn post_themes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ThemeForm>,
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
    match themes::set_active(&state.pool, &state.themes_dir, form.theme.trim()).await {
        Ok(()) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "theme.save",
                &format!("Activated theme {}", form.theme.trim()),
            )
            .await;
            render(&state, session.user.login, session.csrf_token, "", true).await
        }
        Err(AppError::Invalid(msg)) => {
            render(&state, session.user.login, session.csrf_token, &msg, false).await
        }
        Err(err) => Err(err),
    }
}

pub async fn post_customizer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CustomizerForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let input = if form.reset == "1" {
        Customizer {
            accent_color: String::new(),
            bg_color: String::new(),
            text_color: String::new(),
            font_family: String::new(),
            max_width: String::new(),
            custom_css: String::new(),
        }
    } else {
        Customizer {
            accent_color: form.accent_color,
            bg_color: form.bg_color,
            text_color: form.text_color,
            font_family: form.font_family,
            max_width: form.max_width,
            custom_css: form.custom_css,
        }
    };
    match themes::save_customizer(&state.pool, &input).await {
        Ok(()) => {
            let detail = if form.reset == "1" {
                "Reset theme customizer"
            } else {
                "Updated theme customizer"
            };
            crate::activity::record(&state.pool, &session.user.login, "theme.customize", detail)
                .await;
            render(&state, session.user.login, session.csrf_token, "", true).await
        }
        Err(AppError::Invalid(msg)) => {
            render(&state, session.user.login, session.csrf_token, &msg, false).await
        }
        Err(err) => Err(err),
    }
}

async fn render(
    state: &AppState,
    login: String,
    csrf_token: String,
    error: &str,
    saved: bool,
) -> Result<Response, AppError> {
    let active = themes::active(&state.pool).await?;
    let customizer = themes::load_customizer(&state.pool).await?;
    let html = ThemesTemplate {
        login,
        csrf_token,
        nav: "themes",
        themes: themes::list(&state.themes_dir, &active),
        customizer,
        error: error.to_string(),
        saved,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
