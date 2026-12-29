use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::comments;
use crate::content::{self, SaveInput};
use crate::error::AppError;
use crate::media;
use crate::render::markdown_to_html;
use crate::routes::api::api_user;
use crate::settings;
use crate::types;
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
    #[serde(rename = "_embedded", skip_serializing_if = "Option::is_none")]
    embedded: Option<serde_json::Value>,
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

#[derive(Serialize)]
struct WpComment {
    id: i64,
    post: i64,
    parent: i64,
    author_name: String,
    content: Rendered,
    status: String,
}

#[derive(Serialize)]
struct WpUser {
    id: i64,
    name: String,
    slug: String,
    link: String,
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

#[derive(Deserialize, Default)]
pub struct ListParams {
    #[serde(default)]
    page: Option<usize>,
    #[serde(default)]
    per_page: Option<usize>,
    #[serde(default)]
    search: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    categories: String,
    #[serde(default)]
    tags: String,
    #[serde(default)]
    post: Option<i64>,
    #[serde(default)]
    orderby: String,
    #[serde(default)]
    order: String,
    #[serde(default, rename = "_embed")]
    embed: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct ShowParams {
    #[serde(default, rename = "_embed")]
    embed: Option<String>,
}

fn wants_embed(param: &Option<String>) -> bool {
    match param.as_deref() {
        None => false,
        Some(v) => !matches!(v.trim(), "0" | "false" | "False"),
    }
}

fn parse_id_list(raw: &str) -> Vec<i64> {
    raw.split(',')
        .filter_map(|part| part.trim().parse::<i64>().ok())
        .filter(|id| *id > 0)
        .collect()
}

#[derive(Deserialize, Default)]
pub struct DeleteParams {
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
pub struct PostWrite {
    title: Option<TextField>,
    content: Option<TextField>,
    excerpt: Option<TextField>,
    #[serde(default)]
    slug: Option<String>,
    status: Option<String>,
    body_markdown: Option<String>,
    featured_media: Option<i64>,
    parent: Option<i64>,
    menu_order: Option<i64>,
    sticky: Option<bool>,
    comment_status: Option<String>,
}

#[derive(Deserialize)]
pub struct TermWrite {
    name: String,
    #[serde(default)]
    slug: String,
}

#[derive(Deserialize)]
pub struct MediaUpdate {
    title: Option<TextField>,
    alt_text: Option<String>,
}

#[derive(Deserialize)]
pub struct CommentWrite {
    post: i64,
    #[serde(default)]
    parent: i64,
    author_name: Option<String>,
    author_email: Option<String>,
    content: Option<TextField>,
}

#[derive(Deserialize)]
pub struct CommentUpdate {
    status: String,
}

#[derive(Deserialize)]
pub struct SettingsWrite {
    title: Option<String>,
    description: Option<String>,
    posts_per_page: Option<i64>,
}

pub async fn root(State(state): State<AppState>) -> Result<Response, AppError> {
    let site = settings::load(&state.pool).await?;
    let body = serde_json::json!({
        "name": site.title,
        "description": site.tagline,
        "url": state.public_url,
        "home": state.public_url,
        "namespaces": ["wp/v2"],
        "routes": {
            "/": { "namespace": "", "methods": ["GET"] },
            "/wp/v2": { "namespace": "wp/v2", "methods": ["GET"] },
            "/wp/v2/posts": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/pages": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/media": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/categories": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/tags": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/comments": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/users": { "namespace": "wp/v2", "methods": ["GET"] },
            "/wp/v2/types": { "namespace": "wp/v2", "methods": ["GET"] },
            "/wp/v2/taxonomies": { "namespace": "wp/v2", "methods": ["GET"] },
            "/wp/v2/settings": { "namespace": "wp/v2", "methods": ["GET", "POST"] },
            "/wp/v2/search": { "namespace": "wp/v2", "methods": ["GET"] },
        }
    });
    json_body(StatusCode::OK, &body)
}

pub async fn v2_index(State(state): State<AppState>) -> Result<Response, AppError> {
    let body = serde_json::json!({
        "namespace": "wp/v2",
        "routes": {
            "/wp/v2/posts": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/posts") } },
            "/wp/v2/pages": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/pages") } },
            "/wp/v2/media": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/media") } },
            "/wp/v2/categories": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/categories") } },
            "/wp/v2/tags": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/tags") } },
            "/wp/v2/comments": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/comments") } },
            "/wp/v2/users": { "methods": ["GET"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/users") } },
            "/wp/v2/types": { "methods": ["GET"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/types") } },
            "/wp/v2/taxonomies": { "methods": ["GET"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/taxonomies") } },
            "/wp/v2/settings": { "methods": ["GET", "POST"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/settings") } },
            "/wp/v2/search": { "methods": ["GET"], "_links": { "self": absolute(&state.public_url, "/wp-json/wp/v2/search") } },
        }
    });
    json_body(StatusCode::OK, &body)
}

pub async fn posts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    list_posts(&state, &headers, "post", &params).await
}

pub async fn pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    list_posts(&state, &headers, "page", &params).await
}

pub async fn post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(params): Query<ShowParams>,
) -> Result<Response, AppError> {
    show_post(&state, &headers, id, "post", wants_embed(&params.embed)).await
}

pub async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(params): Query<ShowParams>,
) -> Result<Response, AppError> {
    show_post(&state, &headers, id, "page", wants_embed(&params.embed)).await
}

pub async fn create_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<PostWrite>,
) -> Result<Response, AppError> {
    save_post_kind(&state, &headers, None, "post", body.0).await
}

pub async fn update_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<PostWrite>,
) -> Result<Response, AppError> {
    save_post_kind(&state, &headers, Some(id), "post", body.0).await
}

pub async fn delete_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(params): Query<DeleteParams>,
) -> Result<Response, AppError> {
    delete_post_kind(&state, &headers, id, "post", params.force).await
}

pub async fn create_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<PostWrite>,
) -> Result<Response, AppError> {
    save_post_kind(&state, &headers, None, "page", body.0).await
}

pub async fn update_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<PostWrite>,
) -> Result<Response, AppError> {
    save_post_kind(&state, &headers, Some(id), "page", body.0).await
}

pub async fn delete_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(params): Query<DeleteParams>,
) -> Result<Response, AppError> {
    delete_post_kind(&state, &headers, id, "page", params.force).await
}

async fn save_post_kind(
    state: &AppState,
    headers: &HeaderMap,
    existing_id: Option<i64>,
    post_type: &str,
    body: PostWrite,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::can_write_posts(&user) || (post_type == "page" && !users::can_manage_pages(&user)) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_create",
            "Sorry, you are not allowed to manage this content.",
        ));
    }
    let existing = if let Some(id) = existing_id {
        let Some(post) = content::find_by_id(&state.pool, id).await? else {
            return Ok(missing_post());
        };
        if post.post_type != post_type {
            return Ok(missing_post());
        }
        if !content::can_edit(&user, post.author_id) {
            return Ok(wp_error(
                StatusCode::FORBIDDEN,
                "rest_cannot_edit",
                "Sorry, you are not allowed to edit this item.",
            ));
        }
        Some(post)
    } else {
        None
    };

    let title = body
        .title
        .as_ref()
        .map(|f| f.text().to_string())
        .or_else(|| existing.as_ref().map(|p| p.title.clone()))
        .unwrap_or_default();
    let body_markdown = body
        .body_markdown
        .or_else(|| body.content.as_ref().map(|f| f.text().to_string()))
        .or_else(|| existing.as_ref().map(|p| p.body_markdown.clone()))
        .unwrap_or_default();
    let excerpt_input = body
        .excerpt
        .as_ref()
        .map(|f| f.text().to_string())
        .or_else(|| existing.as_ref().map(|p| p.excerpt.clone()))
        .unwrap_or_default();
    let slug_input = body
        .slug
        .or_else(|| existing.as_ref().map(|p| p.slug.clone()))
        .unwrap_or_default();
    let status = match body.status.as_deref() {
        Some(raw) => match map_status(Some(raw)) {
            Some(s) => s,
            None => {
                return Ok(wp_error(
                    StatusCode::BAD_REQUEST,
                    "rest_invalid_param",
                    "Invalid status.",
                ));
            }
        },
        None => existing
            .as_ref()
            .and_then(|p| map_status(Some(&p.status)))
            .unwrap_or("draft"),
    };
    let categories = if let Some(ref p) = existing {
        content::term_names(&state.pool, p.id, "category").await?
    } else {
        String::new()
    };
    let tags = if let Some(ref p) = existing {
        content::term_names(&state.pool, p.id, "tag").await?
    } else {
        String::new()
    };
    let featured_media_id = match body.featured_media {
        Some(0) => None,
        Some(id) => Some(id),
        None => existing.as_ref().and_then(|p| p.featured_media_id),
    };
    let parent_id = match body.parent {
        Some(0) => None,
        Some(id) => Some(id),
        None => existing.as_ref().and_then(|p| p.parent_id),
    };
    let menu_order = body
        .menu_order
        .or_else(|| existing.as_ref().map(|p| p.menu_order))
        .unwrap_or(0);
    let sticky = body
        .sticky
        .or_else(|| existing.as_ref().map(|p| p.sticky))
        .unwrap_or(false);
    let comments_open = match body.comment_status.as_deref() {
        Some("closed") => false,
        Some("open") => true,
        _ => existing.as_ref().is_none_or(|p| p.comments_open),
    };

    let saved = content::save(
        &state.pool,
        &state.data_dir,
        SaveInput {
            existing_id,
            author_id: user.id,
            post_type,
            title: &title,
            slug_input: &slug_input,
            body_markdown: &body_markdown,
            excerpt_input: &excerpt_input,
            status,
            scheduled_at: "",
            categories: &categories,
            tags: &tags,
            featured_media_id,
            parent_id,
            menu_order,
            sticky,
            comments_open,
            password: None,
        },
    )
    .await;
    match saved {
        Ok(id) => {
            let post = content::find_by_id(&state.pool, id)
                .await?
                .ok_or_else(|| AppError::Invalid("Missing item.".into()))?;
            let item = wp_post(state, &post, false).await?;
            let code = if existing_id.is_some() {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            json_body(code, &item)
        }
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

async fn delete_post_kind(
    state: &AppState,
    headers: &HeaderMap,
    id: i64,
    post_type: &str,
    force: bool,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    if post.post_type != post_type {
        return Ok(missing_post());
    }
    if !content::can_edit(&user, post.author_id)
        || (post_type == "page" && !users::can_manage_pages(&user))
    {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_delete",
            "Sorry, you are not allowed to delete this item.",
        ));
    }
    let previous = wp_post(state, &post, false).await?;
    if force {
        if post.status != "trash" {
            content::move_to_trash(&state.pool, id).await?;
        }
        content::delete_permanently(&state.pool, id).await?;
        json_body(
            StatusCode::OK,
            &serde_json::json!({ "deleted": true, "previous": previous }),
        )
    } else {
        content::move_to_trash(&state.pool, id).await?;
        let trashed = content::find_by_id(&state.pool, id)
            .await?
            .ok_or_else(|| AppError::Invalid("Missing item.".into()))?;
        json_body(StatusCode::OK, &wp_post(state, &trashed, false).await?)
    }
}

pub async fn media(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    let mut items: Vec<WpMedia> = media::list(&state.pool)
        .await?
        .into_iter()
        .map(|item| wp_media(&state, &item))
        .collect();
    if !params.search.trim().is_empty() {
        let needle = params.search.trim().to_ascii_lowercase();
        items.retain(|m| {
            m.title.rendered.to_ascii_lowercase().contains(&needle)
                || m.alt_text.to_ascii_lowercase().contains(&needle)
        });
    }
    paginated_json(&items, &params)
}

pub async fn upload_media(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !media::can_upload(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_create",
            "Sorry, you are not allowed to upload media.",
        ));
    }
    let mut original_name = String::from("upload");
    let mut alt = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::Invalid("Could not read upload.".into()))?
    {
        match field.name().unwrap_or("") {
            "alt_text" | "alt" => {
                alt = field.text().await.unwrap_or_default();
            }
            "file" => {
                original_name = field.file_name().unwrap_or("upload").to_string();
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|_| AppError::Invalid("Could not read file.".into()))?
                        .to_vec(),
                );
            }
            _ => {}
        }
    }
    let Some(bytes) = file_bytes else {
        return Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_upload_no_data",
            "No file uploaded.",
        ));
    };
    match media::store(
        &state.pool,
        &state.data_dir,
        user.id,
        &original_name,
        &alt,
        &bytes,
    )
    .await
    {
        Ok(item) => json_body(StatusCode::CREATED, &wp_media(&state, &item)),
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_upload_invalid",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

pub async fn media_item(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(item) = media::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    json_body(StatusCode::OK, &wp_media(&state, &item))
}

pub async fn update_media(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<MediaUpdate>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    let Some(existing) = media::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    if !media::can_modify(&state.pool, &user, id).await? {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_edit",
            "Sorry, you are not allowed to edit this media.",
        ));
    }
    let name = body
        .title
        .as_ref()
        .map(|t| t.text().to_string())
        .unwrap_or(existing.original_name);
    let alt = body.alt_text.clone().unwrap_or(existing.alt);
    media::update_meta(&state.pool, id, &name, &alt).await?;
    let updated = media::find_by_id(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::Invalid("Missing media.".into()))?;
    json_body(StatusCode::OK, &wp_media(&state, &updated))
}

pub async fn delete_media(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    let Some(existing) = media::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    if !media::can_modify(&state.pool, &user, id).await? {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_delete",
            "Sorry, you are not allowed to delete this media.",
        ));
    }
    let previous = wp_media(&state, &existing);
    media::delete(&state.pool, &state.data_dir, id).await?;
    json_body(
        StatusCode::OK,
        &serde_json::json!({ "deleted": true, "previous": previous }),
    )
}

pub async fn categories(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    list_terms(&state, "category", "category", &params).await
}

pub async fn tags(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    list_terms(&state, "tag", "post_tag", &params).await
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

pub async fn create_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<TermWrite>,
) -> Result<Response, AppError> {
    create_term_kind(&state, &headers, "category", "category", body.0).await
}

pub async fn update_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<TermWrite>,
) -> Result<Response, AppError> {
    update_term_kind(&state, &headers, id, "category", "category", body.0).await
}

pub async fn delete_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    delete_term_kind(&state, &headers, id, "category", "category").await
}

pub async fn create_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<TermWrite>,
) -> Result<Response, AppError> {
    create_term_kind(&state, &headers, "tag", "post_tag", body.0).await
}

pub async fn update_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<TermWrite>,
) -> Result<Response, AppError> {
    update_term_kind(&state, &headers, id, "tag", "post_tag", body.0).await
}

pub async fn delete_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    delete_term_kind(&state, &headers, id, "tag", "post_tag").await
}

async fn create_term_kind(
    state: &AppState,
    headers: &HeaderMap,
    taxonomy: &str,
    wp_taxonomy: &'static str,
    body: TermWrite,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::can_manage_pages(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_create",
            "Sorry, you are not allowed to create terms.",
        ));
    }
    match content::create_term(&state.pool, taxonomy, &body.name, &body.slug).await {
        Ok(id) => {
            let term = content::find_term_by_id(&state.pool, id, taxonomy)
                .await?
                .ok_or_else(|| AppError::Invalid("Missing term.".into()))?;
            json_body(StatusCode::CREATED, &to_wp_term(term, wp_taxonomy))
        }
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

async fn update_term_kind(
    state: &AppState,
    headers: &HeaderMap,
    id: i64,
    taxonomy: &str,
    wp_taxonomy: &'static str,
    body: TermWrite,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::can_manage_pages(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_edit",
            "Sorry, you are not allowed to edit terms.",
        ));
    }
    match content::update_term(&state.pool, id, taxonomy, &body.name, &body.slug).await {
        Ok(()) => {
            let term = content::find_term_by_id(&state.pool, id, taxonomy)
                .await?
                .ok_or_else(|| AppError::Invalid("Missing term.".into()))?;
            json_body(StatusCode::OK, &to_wp_term(term, wp_taxonomy))
        }
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

async fn delete_term_kind(
    state: &AppState,
    headers: &HeaderMap,
    id: i64,
    taxonomy: &str,
    wp_taxonomy: &'static str,
) -> Result<Response, AppError> {
    let Some(user) = api_user(state, headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::can_manage_pages(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_delete",
            "Sorry, you are not allowed to delete terms.",
        ));
    }
    let Some(existing) = content::find_term_by_id(&state.pool, id, taxonomy).await? else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_term_invalid",
            "Term does not exist.",
        ));
    };
    let previous = to_wp_term(existing, wp_taxonomy);
    content::delete_term(&state.pool, id, taxonomy).await?;
    json_body(
        StatusCode::OK,
        &serde_json::json!({ "deleted": true, "previous": previous }),
    )
}

pub async fn list_comments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    let user = api_user(&state, &headers).await?;
    let is_mod = user.as_ref().is_some_and(comments::can_moderate);
    let mut rows = if is_mod {
        comments::list_admin(&state.pool).await?
    } else if let Some(post_id) = params.post {
        comments::list_approved(&state.pool, post_id).await?
    } else {
        comments::list_admin(&state.pool)
            .await?
            .into_iter()
            .filter(|c| c.status == "approved")
            .collect()
    };
    if let Some(post_id) = params.post {
        rows.retain(|c| c.post_id == post_id);
    }
    let items: Vec<WpComment> = rows.into_iter().map(to_wp_comment).collect();
    paginated_json(&items, &params)
}

pub async fn create_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<CommentWrite>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_by_id(&state.pool, body.post).await? else {
        return Ok(missing_post());
    };
    if post.status != "published" || !post.comments_open {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_comment_closed",
            "Sorry, comments are closed for this item.",
        ));
    }
    let user = api_user(&state, &headers).await?;
    let (name, email, status) = if let Some(user) = user {
        let acc = users::find_account(&state.pool, user.id).await?;
        let name = body
            .author_name
            .clone()
            .or_else(|| acc.as_ref().map(|a| a.display_name.clone()))
            .unwrap_or(user.login);
        let email = body
            .author_email
            .clone()
            .or_else(|| acc.map(|a| a.email))
            .unwrap_or_default();
        (name, email, "approved")
    } else {
        let disc = settings::discussion(&state.pool).await?;
        if !disc.comments_enabled {
            return Ok(wp_error(
                StatusCode::FORBIDDEN,
                "rest_comment_closed",
                "Comments are disabled.",
            ));
        }
        (
            body.author_name.clone().unwrap_or_default(),
            body.author_email.clone().unwrap_or_default(),
            if disc.comments_auto_approve {
                "approved"
            } else {
                "pending"
            },
        )
    };
    let text = body
        .content
        .as_ref()
        .map(|c| c.text().to_string())
        .unwrap_or_default();
    let parent = if body.parent > 0 {
        Some(body.parent)
    } else {
        None
    };
    match comments::submit_with_status(&state.pool, post.id, parent, &name, &email, &text, status)
        .await
    {
        Ok(id) => {
            let item = WpComment {
                id,
                post: post.id,
                parent: parent.unwrap_or(0),
                author_name: name,
                content: Rendered {
                    rendered: text,
                    protected: None,
                },
                status: status.into(),
            };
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

pub async fn update_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::Json<CommentUpdate>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !comments::can_moderate(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_edit",
            "Sorry, you are not allowed to moderate comments.",
        ));
    }
    let status = match body.status.as_str() {
        "approve" | "approved" => "approved",
        "hold" | "pending" => "pending",
        "spam" => "spam",
        "trash" => "trash",
        _ => {
            return Ok(wp_error(
                StatusCode::BAD_REQUEST,
                "rest_invalid_param",
                "Invalid comment status.",
            ));
        }
    };
    match comments::set_status(&state.pool, id, status).await {
        Ok(()) => json_body(
            StatusCode::OK,
            &serde_json::json!({ "id": id, "status": status }),
        ),
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_comment_invalid_id",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

pub async fn delete_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !comments::can_moderate(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_cannot_delete",
            "Sorry, you are not allowed to delete comments.",
        ));
    }
    match comments::set_status(&state.pool, id, "trash").await {
        Ok(()) => json_body(
            StatusCode::OK,
            &serde_json::json!({ "deleted": true, "id": id }),
        ),
        Err(AppError::Invalid(msg)) => Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_comment_invalid_id",
            &msg,
        )),
        Err(err) => Err(err),
    }
}

pub async fn list_users(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    let items: Vec<WpUser> = users::list_accounts(&state.pool)
        .await?
        .into_iter()
        .map(|acc| to_wp_user(&state, acc))
        .collect();
    paginated_json(&items, &params)
}

pub async fn user_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    let Some(acc) = users::find_account(&state.pool, user.id).await? else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_user_invalid_id",
            "Invalid user ID.",
        ));
    };
    json_body(StatusCode::OK, &to_wp_user(&state, acc))
}

pub async fn show_user(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(acc) = users::find_account(&state.pool, id).await? else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_user_invalid_id",
            "Invalid user ID.",
        ));
    };
    json_body(StatusCode::OK, &to_wp_user(&state, acc))
}

pub async fn wp_types(State(state): State<AppState>) -> Result<Response, AppError> {
    let mut map = serde_json::Map::new();
    map.insert(
        "post".into(),
        serde_json::json!({ "name": "Posts", "slug": "post", "rest_base": "posts" }),
    );
    map.insert(
        "page".into(),
        serde_json::json!({ "name": "Pages", "slug": "page", "rest_base": "pages" }),
    );
    for custom in types::list_types(&state.pool).await? {
        map.insert(
            custom.slug.clone(),
            serde_json::json!({ "name": custom.label, "slug": custom.slug, "rest_base": custom.slug }),
        );
    }
    json_body(StatusCode::OK, &map)
}

pub async fn wp_taxonomies(State(state): State<AppState>) -> Result<Response, AppError> {
    let mut map = serde_json::Map::new();
    map.insert(
        "category".into(),
        serde_json::json!({ "name": "Categories", "slug": "category", "rest_base": "categories" }),
    );
    map.insert(
        "post_tag".into(),
        serde_json::json!({ "name": "Tags", "slug": "post_tag", "rest_base": "tags" }),
    );
    for tax in types::list_taxonomies(&state.pool).await? {
        map.insert(
            tax.slug.clone(),
            serde_json::json!({ "name": tax.label, "slug": tax.slug, "rest_base": tax.slug }),
        );
    }
    json_body(StatusCode::OK, &map)
}

pub async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::is_admin(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_forbidden",
            "Sorry, you are not allowed to read settings.",
        ));
    }
    let site = settings::load(&state.pool).await?;
    let reading = settings::reading(&state.pool).await?;
    json_body(
        StatusCode::OK,
        &serde_json::json!({
            "title": site.title,
            "description": site.tagline,
            "url": state.public_url,
            "posts_per_page": reading.posts_per_page,
        }),
    )
}

pub async fn update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::Json<SettingsWrite>,
) -> Result<Response, AppError> {
    let Some(user) = api_user(&state, &headers).await? else {
        return Ok(wp_error(
            StatusCode::UNAUTHORIZED,
            "rest_not_logged_in",
            "Authentication required.",
        ));
    };
    if !users::is_admin(&user) {
        return Ok(wp_error(
            StatusCode::FORBIDDEN,
            "rest_forbidden",
            "Sorry, you are not allowed to edit settings.",
        ));
    }
    let site = settings::load(&state.pool).await?;
    let title = body.title.as_deref().unwrap_or(&site.title);
    let tagline = body.description.as_deref().unwrap_or(&site.tagline);
    if let Err(AppError::Invalid(msg)) = settings::validate(title, tagline) {
        return Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        ));
    }
    settings::put_raw(&state.pool, "site_title", title.trim()).await?;
    settings::put_raw(&state.pool, "site_tagline", tagline.trim()).await?;
    let reading = settings::reading(&state.pool).await?;
    if let Some(per_page) = body.posts_per_page
        && let Err(AppError::Invalid(msg)) = settings::save_reading(
            &state.pool,
            per_page,
            reading.front_page_id,
            reading.posts_page_id,
            reading.discourage_search_engines,
        )
        .await
    {
        return Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_invalid_param",
            &msg,
        ));
    }
    get_settings(State(state), headers).await
}

pub async fn search(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Response, AppError> {
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::search_published(&state.pool, &params.search).await?;
    let items: Vec<serde_json::Value> = posts
        .into_iter()
        .map(|p| {
            let path = content::permalink(&style, &p);
            serde_json::json!({
                "id": p.id,
                "title": p.title,
                "url": absolute(&state.public_url, &path),
                "type": "post",
                "subtype": p.post_type,
            })
        })
        .collect();
    paginated_json(&items, &params)
}

async fn list_posts(
    state: &AppState,
    headers: &HeaderMap,
    post_type: &str,
    params: &ListParams,
) -> Result<Response, AppError> {
    let mut posts = if !params.status.is_empty() && params.status != "publish" {
        let Some(user) = api_user(state, headers).await? else {
            return Ok(wp_error(
                StatusCode::UNAUTHORIZED,
                "rest_not_logged_in",
                "Authentication required to query non-published statuses.",
            ));
        };
        let author_id = if matches!(user.role.as_str(), "author" | "contributor") {
            Some(user.id)
        } else {
            None
        };
        let mapped = map_status(Some(&params.status)).unwrap_or("");
        content::list_admin(&state.pool, post_type, author_id)
            .await?
            .into_iter()
            .filter(|p| params.status == "any" || p.status == mapped)
            .collect()
    } else {
        content::list_published(&state.pool, post_type).await?
    };

    if !params.slug.trim().is_empty() {
        let slug = params.slug.trim();
        posts.retain(|p| p.slug == slug);
    }
    if !params.search.trim().is_empty() {
        let needle = params.search.trim().to_ascii_lowercase();
        posts.retain(|p| {
            p.title.to_ascii_lowercase().contains(&needle)
                || p.body_markdown.to_ascii_lowercase().contains(&needle)
        });
    }
    let asc = params.order.eq_ignore_ascii_case("asc");
    match params.orderby.as_str() {
        "title" => posts.sort_by_key(|a| a.title.to_lowercase()),
        "id" => posts.sort_by_key(|p| p.id),
        _ => {}
    }
    if (asc && matches!(params.orderby.as_str(), "" | "date"))
        || (!asc && matches!(params.orderby.as_str(), "title" | "id"))
    {
        posts.reverse();
    }

    let cat_filter = parse_id_list(&params.categories);
    let tag_filter = parse_id_list(&params.tags);
    let embed = wants_embed(&params.embed);
    let mut items = Vec::with_capacity(posts.len());
    for post in posts {
        let item = wp_post(state, &post, embed).await?;
        if !cat_filter.is_empty() && !item.categories.iter().any(|id| cat_filter.contains(id)) {
            continue;
        }
        if !tag_filter.is_empty() && !item.tags.iter().any(|id| tag_filter.contains(id)) {
            continue;
        }
        items.push(item);
    }
    paginated_json(&items, params)
}

async fn show_post(
    state: &AppState,
    headers: &HeaderMap,
    id: i64,
    post_type: &str,
    embed: bool,
) -> Result<Response, AppError> {
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(missing_post());
    };
    if post.post_type != post_type {
        return Ok(missing_post());
    }
    if post.status != "published" {
        let Some(user) = api_user(state, headers).await? else {
            return Ok(missing_post());
        };
        if !content::can_edit(&user, post.author_id) {
            return Ok(missing_post());
        }
    }
    json_body(StatusCode::OK, &wp_post(state, &post, embed).await?)
}

async fn list_terms(
    state: &AppState,
    taxonomy: &str,
    wp_taxonomy: &'static str,
    params: &ListParams,
) -> Result<Response, AppError> {
    let mut items: Vec<WpTerm> = content::list_terms(&state.pool, taxonomy)
        .await?
        .into_iter()
        .map(|term| to_wp_term(term, wp_taxonomy))
        .collect();
    if !params.slug.trim().is_empty() {
        let slug = params.slug.trim();
        items.retain(|t| t.slug == slug);
    }
    if !params.search.trim().is_empty() {
        let needle = params.search.trim().to_ascii_lowercase();
        items.retain(|t| t.name.to_ascii_lowercase().contains(&needle));
    }
    paginated_json(&items, params)
}

async fn show_term(
    state: &AppState,
    id: i64,
    taxonomy: &str,
    wp_taxonomy: &'static str,
) -> Result<Response, AppError> {
    let Some(term) = content::find_term_by_id(&state.pool, id, taxonomy).await? else {
        return Ok(wp_error(
            StatusCode::NOT_FOUND,
            "rest_term_invalid",
            "Term does not exist.",
        ));
    };
    json_body(StatusCode::OK, &to_wp_term(term, wp_taxonomy))
}

fn to_wp_term(term: content::ListedTerm, wp_taxonomy: &'static str) -> WpTerm {
    WpTerm {
        id: term.id,
        count: term.count,
        name: term.name,
        slug: term.slug,
        taxonomy: wp_taxonomy,
        parent: 0,
    }
}

fn to_wp_comment(comment: comments::Comment) -> WpComment {
    WpComment {
        id: comment.id,
        post: comment.post_id,
        parent: comment.parent_id.unwrap_or(0),
        author_name: comment.author_name,
        content: Rendered {
            rendered: comment.body,
            protected: None,
        },
        status: comment.status,
    }
}

fn to_wp_user(state: &AppState, acc: users::Account) -> WpUser {
    let name = if acc.display_name.trim().is_empty() {
        acc.login.clone()
    } else {
        acc.display_name
    };
    WpUser {
        id: acc.id,
        name,
        link: absolute(&state.public_url, &format!("/author/{}", acc.login)),
        slug: acc.login,
    }
}

async fn wp_post(state: &AppState, post: &content::Post, embed: bool) -> Result<WpPost, AppError> {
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
    let categories = content::term_ids(&state.pool, post.id, "category").await?;
    let tags = content::term_ids(&state.pool, post.id, "tag").await?;
    let embedded = if embed {
        let mut obj = serde_json::Map::new();
        if let Some(acc) = users::find_account(&state.pool, post.author_id).await? {
            obj.insert("author".into(), serde_json::json!([to_wp_user(state, acc)]));
        }
        if let Some(mid) = post.featured_media_id
            && let Some(item) = media::find_by_id(&state.pool, mid).await?
        {
            obj.insert(
                "wp:featuredmedia".into(),
                serde_json::json!([wp_media(state, &item)]),
            );
        }
        let mut cat_terms = Vec::new();
        for cid in &categories {
            if let Some(t) = content::find_term_by_id(&state.pool, *cid, "category").await? {
                cat_terms.push(to_wp_term(t, "category"));
            }
        }
        let mut tag_terms = Vec::new();
        for tid in &tags {
            if let Some(t) = content::find_term_by_id(&state.pool, *tid, "tag").await? {
                tag_terms.push(to_wp_term(t, "post_tag"));
            }
        }
        obj.insert("wp:term".into(), serde_json::json!([cat_terms, tag_terms]));
        Some(serde_json::Value::Object(obj))
    } else {
        None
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
        categories,
        tags,
        embedded,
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

fn paginated_json<T: Serialize>(items: &[T], params: &ListParams) -> Result<Response, AppError> {
    let total = items.len();
    let per_page = params.per_page.unwrap_or(10).clamp(1, 100);
    let total_pages = total.div_ceil(per_page).max(1);
    let page = params.page.unwrap_or(1).max(1);
    if page > total_pages && total > 0 {
        return Ok(wp_error(
            StatusCode::BAD_REQUEST,
            "rest_post_invalid_page_number",
            "The page number requested is larger than the number of pages available.",
        ));
    }
    let start = (page - 1) * per_page;
    let end = (start + per_page).min(total);
    let slice = if start < total {
        &items[start..end]
    } else {
        &[]
    };
    let mut response = json_body(StatusCode::OK, &slice)?;
    if let Ok(v) = HeaderValue::from_str(&total.to_string()) {
        response
            .headers_mut()
            .insert(header::HeaderName::from_static("x-wp-total"), v);
    }
    if let Ok(v) = HeaderValue::from_str(&total_pages.to_string()) {
        response
            .headers_mut()
            .insert(header::HeaderName::from_static("x-wp-totalpages"), v);
    }
    Ok(response)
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
        "trash" => Some("trash"),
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
