use askama::Template;
use axum::extract::{Form, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::content::{self, Post};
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
    posts_per_page: i64,
    front_page_id: i64,
    posts_page_id: i64,
    discourage_search_engines: bool,
    comments_enabled: bool,
    comments_auto_approve: bool,
    registration_enabled: bool,
    default_role: String,
    pages: Vec<Post>,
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
    posts_per_page: String,
    #[serde(default)]
    front_page_id: String,
    #[serde(default)]
    posts_page_id: String,
    #[serde(default)]
    reading_present: String,
    #[serde(default)]
    discourage_search_engines: String,
    #[serde(default)]
    comments_enabled: String,
    #[serde(default)]
    comments_auto_approve: String,
    #[serde(default)]
    registration_enabled: String,
    #[serde(default)]
    default_role: String,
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
    let current_reading = settings::reading(&state.pool).await?;
    let current_discussion = settings::discussion(&state.pool).await?;
    let current_membership = settings::membership(&state.pool).await?;
    let posts_per_page = if form.posts_per_page.trim().is_empty() {
        current_reading.posts_per_page
    } else {
        form.posts_per_page
            .trim()
            .parse::<i64>()
            .unwrap_or_default()
    };
    let front_page_id = if form.front_page_id.is_empty() {
        current_reading.front_page_id
    } else {
        content::parse_optional_id(&form.front_page_id)
    };
    let posts_page_id = if form.posts_page_id.is_empty() {
        current_reading.posts_page_id
    } else {
        content::parse_optional_id(&form.posts_page_id)
    };
    let has_toggles = form.reading_present == "1";
    let discourage_search_engines = if has_toggles {
        form.discourage_search_engines == "1"
    } else {
        current_reading.discourage_search_engines
    };
    let comments_enabled = if has_toggles {
        form.comments_enabled == "1"
    } else {
        current_discussion.comments_enabled
    };
    let comments_auto_approve = if has_toggles {
        form.comments_auto_approve == "1"
    } else {
        current_discussion.comments_auto_approve
    };
    let registration_enabled = if has_toggles {
        form.registration_enabled == "1"
    } else {
        current_membership.registration_enabled
    };
    let default_role = if form.default_role.is_empty() {
        current_membership.default_role
    } else {
        form.default_role.clone()
    };
    let save_result = match settings::save(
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
        Ok(()) => {
            settings::save_reading(
                &state.pool,
                posts_per_page,
                front_page_id,
                posts_page_id,
                discourage_search_engines,
            )
            .await?;
            settings::save_discussion(&state.pool, comments_enabled, comments_auto_approve).await?;
            settings::save_membership(&state.pool, registration_enabled, &default_role).await
        }
        Err(err) => Err(err),
    };
    match save_result {
        Ok(_) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "settings.save",
                &format!("Updated site settings ({})", form.site_title.trim()),
            )
            .await;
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
            let pages = content::list_published(&state.pool, "page").await?;
            let html = SettingsTemplate {
                login: session.user.login,
                csrf_token: session.csrf_token,
                nav: "settings",
                site_title: form.site_title,
                site_tagline: form.site_tagline,
                locale: form.locale,
                footer_widget: form.footer_widget,
                permalink_style: form.permalink_style,
                posts_per_page,
                front_page_id: front_page_id.unwrap_or(0),
                posts_page_id: posts_page_id.unwrap_or(0),
                discourage_search_engines,
                comments_enabled,
                comments_auto_approve,
                registration_enabled,
                default_role,
                pages,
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
    let reading = settings::reading(&state.pool).await?;
    let discussion = settings::discussion(&state.pool).await?;
    let membership = settings::membership(&state.pool).await?;
    let pages = content::list_published(&state.pool, "page").await?;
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
        posts_per_page: reading.posts_per_page,
        front_page_id: reading.front_page_id.unwrap_or(0),
        posts_page_id: reading.posts_page_id.unwrap_or(0),
        discourage_search_engines: reading.discourage_search_engines,
        comments_enabled: discussion.comments_enabled,
        comments_auto_approve: discussion.comments_auto_approve,
        registration_enabled: membership.registration_enabled,
        default_role: membership.default_role,
        pages,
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
