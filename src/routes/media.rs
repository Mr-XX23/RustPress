use askama::Template;
use axum::extract::{Form, Multipart, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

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
    q: String,
    notice: String,
    error: String,
    items: Vec<Media>,
}

#[derive(Deserialize)]
pub struct MediaQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    saved: String,
}

#[derive(Deserialize)]
pub struct MediaUpdateForm {
    csrf_token: String,
    original_name: String,
    #[serde(default)]
    alt: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn library(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MediaQuery>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !media::can_upload(&session.user) {
        return Ok(forbidden());
    }
    let notice = match query.saved.as_str() {
        "updated" => "Media details saved.".into(),
        "deleted" => "Media deleted.".into(),
        _ => String::new(),
    };
    render_library(
        &state,
        session.user.login,
        session.csrf_token,
        query.q,
        notice,
        String::new(),
    )
    .await
}

pub async fn upload_json(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(axum::http::StatusCode::UNAUTHORIZED.into_response());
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
                csrf_token = field.text().await.unwrap_or_default();
            }
            "alt" => {
                alt = field.text().await.unwrap_or_default();
            }
            "file" => {
                original_name = field.file_name().unwrap_or("upload").to_string();
                let data = field
                    .bytes()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
                if data.len() > media::MAX_UPLOAD_BYTES {
                    return Ok((
                        axum::http::StatusCode::BAD_REQUEST,
                        axum::Json(serde_json::json!({ "error": "That file is too large." })),
                    )
                        .into_response());
                }
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }
    if !csrf_ok(&csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(bytes) = file_bytes else {
        return Ok((
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": "Choose a file." })),
        )
            .into_response());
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
        Ok(item) => Ok(axum::Json(serde_json::json!({
            "id": item.id,
            "url": item.url(),
            "preview_url": item.preview_url(),
            "name": item.original_name,
            "mime": item.mime,
        }))
        .into_response()),
        Err(AppError::Invalid(msg)) => Ok((
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": msg })),
        )
            .into_response()),
        Err(err) => Err(err),
    }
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
                        String::new(),
                        String::new(),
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
            String::new(),
            String::new(),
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
            render_library(
                &state,
                session.user.login,
                session.csrf_token,
                String::new(),
                String::new(),
                msg,
            )
            .await
        }
        Err(err) => Err(err),
    }
}

pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<MediaUpdateForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if !media::can_modify(&state.pool, &session.user, id).await? {
        return Ok(forbidden());
    }
    match media::update_meta(&state.pool, id, &form.original_name, &form.alt).await {
        Ok(()) => Ok(see_other("/admin/media?saved=updated")),
        Err(AppError::Invalid(msg)) => {
            render_library(
                &state,
                session.user.login,
                session.csrf_token,
                String::new(),
                String::new(),
                msg,
            )
            .await
        }
        Err(err) => Err(err),
    }
}

pub async fn delete_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if !media::can_modify(&state.pool, &session.user, id).await? {
        return Ok(forbidden());
    }
    media::delete(&state.pool, &state.data_dir, id).await?;
    Ok(see_other("/admin/media?saved=deleted"))
}

async fn render_library(
    state: &AppState,
    login: String,
    csrf_token: String,
    q: String,
    notice: String,
    error: String,
) -> Result<Response, AppError> {
    let mut items = media::list(&state.pool).await?;
    let trimmed = q.trim().to_string();
    if !trimmed.is_empty() {
        let needle = trimmed.to_ascii_lowercase();
        items.retain(|item| {
            item.original_name.to_ascii_lowercase().contains(&needle)
                || item.alt.to_ascii_lowercase().contains(&needle)
                || item.mime.to_ascii_lowercase().contains(&needle)
        });
    }
    let html = MediaTemplate {
        login,
        csrf_token,
        nav: "media",
        q: trimmed,
        notice,
        error,
        items,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
