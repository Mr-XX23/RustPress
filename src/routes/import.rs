use askama::Template;
use axum::extract::{Multipart, State};
use axum::http::{HeaderMap, header};
use axum::response::{Html, IntoResponse, Response};

use crate::AppState;
use crate::error::AppError;
use crate::import::{self, MAX_WXR_BYTES};
use crate::kit::{self, MAX_KIT_BYTES};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_import.html")]
struct ImportTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    error: String,
    notice: String,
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
    render(&session.user.login, &session.csrf_token, "", "")
}

pub async fn export(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let xml = import::export_wxr(&state.pool).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/rss+xml; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"rustpress.wxr\"",
            ),
        ],
        xml,
    )
        .into_response())
}

pub async fn import_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }

    let mut csrf_token = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?
    {
        match field.name().unwrap_or("") {
            "csrf_token" => {
                csrf_token = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "file" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
                if bytes.len() > MAX_WXR_BYTES {
                    return render(
                        &session.user.login,
                        &session.csrf_token,
                        "That WXR file is too large.",
                        "",
                    );
                }
                file_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }
    if !csrf_ok(&csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(bytes) = file_bytes else {
        return render(
            &session.user.login,
            &session.csrf_token,
            "Choose a WXR file.",
            "",
        );
    };
    let xml = String::from_utf8(bytes)
        .map_err(|_| AppError::Invalid("WXR files must be UTF-8 XML.".into()))?;
    match import::import_wxr(&state.pool, &state.data_dir, session.user.id, &xml).await {
        Ok(summary) => render(
            &session.user.login,
            &session.csrf_token,
            "",
            &format!(
                "Imported {} users, {} posts, {} pages, and {} terms.",
                summary.users, summary.posts, summary.pages, summary.terms
            ),
        ),
        Err(AppError::Invalid(msg)) => render(&session.user.login, &session.csrf_token, &msg, ""),
        Err(err) => Err(err),
    }
}

fn render(login: &str, csrf_token: &str, error: &str, notice: &str) -> Result<Response, AppError> {
    let html = ImportTemplate {
        login: login.to_string(),
        csrf_token: csrf_token.to_string(),
        nav: "import",
        error: error.to_string(),
        notice: notice.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn export_kit(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let bytes = kit::export_kit(&state.pool, &state.data_dir).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"rustpress-site.rpkit\"",
            ),
        ],
        bytes,
    )
        .into_response())
}

pub async fn import_kit(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let mut csrf_token = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?
    {
        match field.name().unwrap_or("") {
            "csrf_token" => {
                csrf_token = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "file" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
                if bytes.len() > MAX_KIT_BYTES {
                    return render(
                        &session.user.login,
                        &session.csrf_token,
                        "That site kit exceeds the 50 MB limit.",
                        "",
                    );
                }
                file_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }
    if !csrf_ok(&csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(bytes) = file_bytes else {
        return render(
            &session.user.login,
            &session.csrf_token,
            "Choose a .rpkit or .zip site kit file.",
            "",
        );
    };
    match kit::import_kit(&state.pool, &state.data_dir, session.user.id, &bytes).await {
        Ok(summary) => render(
            &session.user.login,
            &session.csrf_token,
            "",
            &format!(
                "Imported site kit: {} post types, {} posts/pages, {} templates, {} media files, and {} redirects.",
                summary.post_types,
                summary.posts,
                summary.templates,
                summary.media,
                summary.redirects
            ),
        ),
        Err(AppError::Invalid(msg)) => render(&session.user.login, &session.csrf_token, &msg, ""),
        Err(err) => Err(err),
    }
}
