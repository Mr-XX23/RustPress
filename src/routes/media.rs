use askama::Template;
use axum::extract::{Multipart, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};

use crate::AppState;
use crate::error::AppError;
use crate::media::{self, Media};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

#[derive(Template)]
#[template(path = "admin_media.html")]
struct MediaTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    error: String,
    items: Vec<Media>,
}

pub async fn library(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !media::can_upload(&session.user) {
        return Ok(forbidden());
    }
    render_library(
        &state,
        session.user.login,
        session.csrf_token,
        String::new(),
    )
    .await
}

pub async fn upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !media::can_upload(&session.user) {
        return Ok(forbidden());
    }

    let mut csrf_token = String::new();
    let mut alt = String::new();
    let mut original_name = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "csrf_token" => {
                csrf_token = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "alt" => {
                alt = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "file" => {
                original_name = field.file_name().unwrap_or("upload").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
                if bytes.len() > media::MAX_UPLOAD_BYTES {
                    return render_library(
                        &state,
                        session.user.login,
                        session.csrf_token,
                        "That file must be 32 MiB or smaller.".into(),
                    )
                    .await;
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
        return render_library(
            &state,
            session.user.login,
            session.csrf_token,
            "Choose a file.".into(),
        )
        .await;
    };

    match media::store(
        &state.pool,
        &state.data_dir,
        session.user.id,
        &original_name,
        &alt,
        &bytes,
    )
    .await
    {
        Ok(_) => Ok(see_other("/admin/media")),
        Err(AppError::Invalid(msg)) => {
            render_library(&state, session.user.login, session.csrf_token, msg).await
        }
        Err(err) => Err(err),
    }
}

async fn render_library(
    state: &AppState,
    login: String,
    csrf_token: String,
    error: String,
) -> Result<Response, AppError> {
    let items = media::list(&state.pool).await?;
    let html = MediaTemplate {
        login,
        csrf_token,
        nav: "media",
        error,
        items,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
