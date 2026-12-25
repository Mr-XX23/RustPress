use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::content::{self, SaveInput};
use crate::error::AppError;
use crate::media;
use crate::render::markdown_to_html;
use crate::routes::api::api_user;
use crate::settings;
use crate::users;

#[derive(Serialize)]
struct Rendered {
    rendered: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    protected: Option<bool>,
}

#[derive(Serialize)]
struct WpPost {
    id: i64,
    date: String,
    modified: String,
    slug: String,
    status: String,
    #[serde(rename = "type")]
    post_type: String,
    link: String,
    title: Rendered,
    content: Rendered,
    excerpt: Rendered,
    author: i64,
    featured_media: i64,
    comment_status: String,
    sticky: bool,
    parent: i64,
    menu_order: i64,
    categories: Vec<i64>,
    tags: Vec<i64>,
}

#[derive(Serialize)]
struct WpMedia {
    id: i64,
    slug: String,
    status: &'static str,
    #[serde(rename = "type")]
    media_kind: &'static str,
    link: String,
    title: Rendered,
    alt_text: String,
    media_type: String,
    mime_type: String,
    source_url: String,
}

#[derive(Serialize)]
struct WpTerm {
    id: i64,
    count: i64,
    name: String,
    slug: String,
    taxonomy: &'static str,
    parent: i64,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TextField {
    Plain(String),
    Object {
        #[serde(default)]
        raw: String,
        #[serde(default)]
        rendered: String,
    },
}

impl TextField {
    fn text(&self) -> &str {
        match self {
            Self::Plain(value) => value,
            Self::Object { raw, rendered } => {
                if raw.is_empty() {
                    rendered
                } else {
                    raw
                }
            }
        }
    }
}

#[derive(Deserialize)]
pub struct PostWrite {
    title: Option<TextField>,
    content: Option<TextField>,
    #[serde(default)]
    slug: String,
    status: Option<String>,
    body_markdown: Option<String>,
}

pub async fn posts(State(state): State<AppState>) -> Result<Response, AppError> {
    list_posts(&state, "post").await
}

pub async fn pages(State(state): State<AppState>) -> Result<Response, AppError> {
    list_posts(&state, "page").await
}

pub async fn post(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    show_post(&state, id, "post").await
}

pub async fn page(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    show_post(&state, id, "page").await
}

pub async fn create_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<PostWrite>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::can_write_posts(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_create",
            "Sorry, you are not allowed to create posts.",
        ));
    }
    let title = body
        .title
        .as_ref()
        .map(TextField::text)
        .unwrap_or("")
        .to_string();
    let body_markdown = body.body_markdown.clone().unwrap_or_else(|| {
        body.content
            .as_ref()
            .map(TextField::text)
            .unwrap_or("")
            .to_string()
    });
    let Some(status) = map_status(body.status.as_deref()) else {
        return Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            "Invalid status.",
        ));
    };
    let saved = content::save(
        &state.pool,
        &state.data_dir,
        SaveInput {
            existing_id: None,
            author_id: user.id,
            post_type: "post",
            title: &title,
            slug_input: &body.slug,
            body_markdown: &body_markdown,
            status,
            scheduled_at: "",
            categories: "",
            tags: "",
            featured_media_id: None,
            parent_id: None,
            menu_order: 0,
            sticky: false,
            comments_open: true,
            password: None,
        },
    )
    .await;
    match saved {
        Ok(id) => {
            let post = content::find_by_id(&state.pool, id)
                .await?
                .ok_or_else(|| AppError::Invalid("Missing item.".into()))?;
            let item = wp_post(&state, &post).await?;
            json_body(StatusCode::CREATED, &item)
        }
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

pub async fn media(State(state): State<AppState>) -> Result<Response, AppError> {
    let items = media::list(&state.pool)
        .await?
        .into_iter()
        .map(|item| wp_media(&state, &item))
        .collect::<Vec<_>>();
    json_body(StatusCode::OK, &items)
}

pub async fn media_item(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(item) = media::find_by_id(&state.pool, id).await? else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_post_invalid_id",
            "Invalid post ID.",
        ));
    };
    json_body(StatusCode::OK, &wp_media(&state, &item))
}

pub async fn categories(State(state): State<AppState>) -> Result<Response, AppError> {
    list_terms(&state, "category", "category").await
}

pub async fn tags(State(state): State<AppState>) -> Result<Response, AppError> {
    list_terms(&state, "tag", "post_tag").await
}

pub async fn category(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    show_term(&state, id, "category", "category").await
}

pub async fn tag(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Response, AppError> {
    show_term(&state, id, "tag", "post_tag").await
}

async fn list_posts(state: &AppState, post_type: &str) -> Result<Response, AppError> {
    let posts = content::list_published(&state.pool, post_type).await?;
    let mut items = Vec::with_capacity(posts.len());
    for post in posts {
        items.push(wp_post(state, &post).await?);
    }
    json_body(StatusCode::OK, &items)
}

async fn show_post(state: &AppState, id: i64, post_type: &str) -> Result<Response, AppError> {
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    if post.post_type != post_type || post.status != "published" {
        return Ok(missing_post());
    }
    json_body(StatusCode::OK, &wp_post(state, &post).await?)
}

async fn list_terms(
    state: &AppState,
    taxonomy: &str,
    wp_taxonomy: &'static str,
) -> Result<Response, AppError> {
    let items = content::list_terms(&state.pool, taxonomy)
        .await?
        .into_iter()
        .map(|term| WpTerm {
            id: term.id,
            count: term.count,
            name: term.name,
            slug: term.slug,
            taxonomy: wp_taxonomy,
            parent: 0,
        })
        .collect::<Vec<_>>();
    json_body(StatusCode::OK, &items)
}

async fn show_term(
    state: &AppState,
    id: i64,
    taxonomy: &str,
    wp_taxonomy: &'static str,
) -> Result<Response, AppError> {
    let Some(term) = content::list_terms(&state.pool, taxonomy)
        .await?
        .into_iter()
        .find(|term| term.id == id)
    else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_term_invalid",
            "Term does not exist.",
        ));
    };
    json_body(
        StatusCode::OK,
        &WpTerm {
            id: term.id,
            count: term.count,
            name: term.name,
            slug: term.slug,
            taxonomy: wp_taxonomy,
            parent: 0,
        },
    )
}

async fn wp_post(state: &AppState, post: &content::Post) -> Result<WpPost, AppError> {
    let (created_at, updated_at) = post_times(&state.pool, post.id).await?;
    let date = post
        .published_at
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or(created_at);
    let style = settings::permalink_style(&state.pool).await?;
    let path = content::permalink(&style, post);
    let protected = post.password_protected();
    let content_html = if protected {
        String::new()
    } else {
        markdown_to_html(&post.body_markdown)
    };
    let excerpt = if protected {
        String::new()
    } else {
        post.excerpt.clone()
    };
    Ok(WpPost {
        id: post.id,
        date,
        modified: updated_at,
        slug: post.slug.clone(),
        status: wp_status(&post.status).to_string(),
        post_type: post.post_type.clone(),
        link: absolute(&state.public_url, &path),
        title: Rendered {
            rendered: post.title.clone(),
            protected: None,
        },
        content: Rendered {
            rendered: content_html,
            protected: Some(protected),
        },
        excerpt: Rendered {
            rendered: excerpt,
            protected: Some(protected),
        },
        author: post.author_id,
        featured_media: post.featured_media_id.unwrap_or(0),
        comment_status: if post.comments_open {
            "open".into()
        } else {
            "closed".into()
        },
        sticky: post.sticky,
        parent: post.parent_id.unwrap_or(0),
        menu_order: post.menu_order,
        categories: content::term_ids(&state.pool, post.id, "category").await?,
        tags: content::term_ids(&state.pool, post.id, "tag").await?,
    })
}

fn wp_media(state: &AppState, item: &media::Media) -> WpMedia {
    let media_type = if item.is_image() {
        "image"
    } else if item.is_audio() {
        "audio"
    } else if item.is_video() {
        "video"
    } else {
        "file"
    };
    WpMedia {
        id: item.id,
        slug: content::slugify(&item.original_name),
        status: "inherit",
        media_kind: "attachment",
        link: absolute(&state.public_url, &item.url()),
        title: Rendered {
            rendered: item.original_name.clone(),
            protected: None,
        },
        alt_text: item.alt.clone(),
        media_type: media_type.into(),
        mime_type: item.mime.clone(),
        source_url: absolute(&state.public_url, &item.url()),
    }
}

async fn post_times(pool: &crate::db::Pool, id: i64) -> Result<(String, String), AppError> {
    let row = sqlx::query_as::<_, (String, String)>(
        "SELECT created_at, updated_at FROM posts WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

fn map_status(status: Option<&str>) -> Option<&'static str> {
    match status.unwrap_or("draft") {
        "" | "draft" => Some("draft"),
        "publish" | "published" => Some("published"),
        "pending" => Some("pending"),
        "private" => Some("private"),
        "future" | "scheduled" => Some("scheduled"),
        _ => None,
    }
}

fn wp_status(status: &str) -> &str {
    match status {
        "published" => "publish",
        "scheduled" => "future",
        other => other,
    }
}

fn absolute(public_url: &str, path: &str) -> String {
    format!("{}{path}", public_url.trim_end_matches('/'))
}

fn missing_post() -> Response {
    wp_error(
        StatusCode::NOT_FOUND,
        "rest_post_invalid_id",
        "Invalid post ID.",
    )
}

fn wp_error(status: StatusCode, code: &str, message: &str) -> Response {
    let body = serde_json::json!({
        "code": code,
        "message": message,
        "data": { "status": status.as_u16() }
    })
    .to_string();
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response()
}

fn json_body<T: Serialize>(status: StatusCode, value: &T) -> Result<Response, AppError> {
    let body = serde_json::to_vec(value).map_err(|e| AppError::Template(e.to_string()))?;
    Ok((
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response())
}
