use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::app_passwords;
use crate::content::{self, SaveInput};
use crate::error::AppError;
use crate::render::markdown_to_html;
use crate::users::{self, User};

#[derive(Serialize)]
struct ApiItem {
    id: i64,
    slug: String,
    title: String,
    /// Stored Markdown source.
    body_markdown: String,
    /// Sanitized HTML rendered from `body_markdown`.
    body_html: String,
}

pub async fn posts(State(state): State<AppState>) -> Result<Response, AppError> {
    list(&state, "post").await
}

pub async fn pages(State(state): State<AppState>) -> Result<Response, AppError> {
    list(&state, "page").await
}

#[derive(Deserialize)]
pub struct WriteBody {
    title: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    body_markdown: String,
    #[serde(default = "draft_status")]
    status: String,
}

fn draft_status() -> String {
    "draft".into()
}

pub async fn create_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<WriteBody>,
) -> Result<Response, AppError> {
    write_item(&state, &headers, "post", None, body.0).await
}

pub async fn update_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<WriteBody>,
) -> Result<Response, AppError> {
    write_item(&state, &headers, "post", Some(id), body.0).await
}

pub async fn create_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<WriteBody>,
) -> Result<Response, AppError> {
    write_item(&state, &headers, "page", None, body.0).await
}

pub async fn update_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<WriteBody>,
) -> Result<Response, AppError> {
    write_item(&state, &headers, "page", Some(id), body.0).await
}

async fn write_item(
    state: &AppState,
    headers: &HeaderMap,
    post_type: &str,
    id: Option<i64>,
    body: WriteBody,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(json_status(
            StatusCode::UNAUTHORIZED,
            "Authentication required.",
        ));
    };
    if !users::can_write_posts(&user) {
        return Ok(json_status(StatusCode::FORBIDDEN, "forbidden"));
    }
    if post_type == "page" && !users::can_manage_pages(&user) {
        return Ok(json_status(StatusCode::FORBIDDEN, "forbidden"));
    }
    let existing = if let Some(id) = id {
        let Some(existing) = content::find_by_id(&state.pool, id).await? else {
            return Ok(json_status(StatusCode::NOT_FOUND, "Missing item."));
        };
        if existing.post_type != post_type || !content::can_edit(&user, existing.author_id) {
            return Ok(json_status(StatusCode::FORBIDDEN, "forbidden"));
        }
        Some(existing)
    } else {
        None
    };
    let saved = content::save(
        &state.pool,
        &state.data_dir,
        SaveInput {
            existing_id: id,
            author_id: user.id,
            post_type,
            title: &body.title,
            slug_input: &body.slug,
            body_markdown: &body.body_markdown,
            excerpt_input: "",
            status: &body.status,
            scheduled_at: "",
            categories: "",
            tags: "",
            featured_media_id: existing.as_ref().and_then(|post| post.featured_media_id),
            parent_id: existing.as_ref().and_then(|post| post.parent_id),
            menu_order: existing.as_ref().map(|post| post.menu_order).unwrap_or(0),
            sticky: existing.as_ref().is_some_and(|post| post.sticky),
            comments_open: existing.as_ref().is_none_or(|post| post.comments_open),
            password: None,
        },
    )
    .await;
    match saved {
        Ok(saved_id) => {
            let post = content::find_by_id(&state.pool, saved_id)
                .await?
                .ok_or_else(|| AppError::Invalid("Missing item.".into()))?;
            json_item(StatusCode::OK, &post)
        }
        Err(AppError::Invalid(msg)) => Ok(json_status(StatusCode::BAD_REQUEST, &msg)),
        Err(err) => Err(err),
    }
}

pub(crate) async fn api_user(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<User>, AppError> {
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return Ok(None);
    };
    let Some(encoded) = value.strip_prefix("Basic ") else {
        return Ok(None);
    };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded.trim()) else {
        return Ok(None);
    };
    let Ok(pair) = String::from_utf8(decoded) else {
        return Ok(None);
    };
    let Some((login, secret)) = pair.split_once(':') else {
        return Ok(None);
    };
    app_passwords::authenticate(&state.pool, login, secret).await
}

fn public_body_markdown(post: &content::Post) -> String {
    if post.password_protected() {
        String::new()
    } else {
        post.body_markdown.clone()
    }
}

fn public_body_html(post: &content::Post) -> String {
    if post.password_protected() {
        String::new()
    } else {
        markdown_to_html(&post.body_markdown)
    }
}

fn json_item(status: StatusCode, post: &content::Post) -> Result<Response, AppError> {
    let item = ApiItem {
        id: post.id,
        slug: post.slug.clone(),
        title: post.title.clone(),
        body_html: public_body_html(post),
        body_markdown: public_body_markdown(post),
    };
    let body = serde_json::to_vec(&item).map_err(|e| AppError::Template(e.to_string()))?;
    Ok((
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response())
}

fn json_status(status: StatusCode, message: &str) -> Response {
    let body = serde_json::json!({ "error": message }).to_string();
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response()
}

async fn list(state: &AppState, post_type: &str) -> Result<Response, AppError> {
    let items = content::list_published(&state.pool, post_type)
        .await?
        .into_iter()
        .map(|post| {
            let body_html = public_body_html(&post);
            let body_markdown = public_body_markdown(&post);
            ApiItem {
                id: post.id,
                slug: post.slug,
                title: post.title,
                body_html,
                body_markdown,
            }
        })
        .collect::<Vec<_>>();
    let body = serde_json::to_vec(&items).map_err(|e| AppError::Template(e.to_string()))?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response())
}
