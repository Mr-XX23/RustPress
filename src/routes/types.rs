use std::collections::HashMap;

use askama::Template;
use axum::extract::{Form, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};

use crate::AppState;
use crate::content::{self, Post};
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::types::{self, Field, PostType};
use crate::users;

#[derive(Template)]
#[template(path = "admin_types.html")]
struct TypesTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    types: Vec<PostType>,
    taxonomies: Vec<crate::types::Taxonomy>,
    error: String,
    saved: bool,
}

#[derive(Template)]
#[template(path = "admin_type_list.html")]
struct TypeListTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    type_slug: String,
    items: Vec<Post>,
}

#[derive(Clone)]
struct TaxField {
    slug: String,
    label: String,
    value: String,
}

#[derive(Template)]
#[template(path = "admin_type_edit.html")]
struct TypeEditTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    action: String,
    title: String,
    slug: String,
    body_markdown: String,
    status: String,
    featured_media_id: i64,
    featured_preview_url: String,
    media_images: Vec<crate::media::Media>,
    fields: Vec<Field>,
    taxonomies: Vec<TaxField>,
    seo_title: String,
    seo_description: String,
    seo_og_image: String,
    seo_noindex: bool,
    error: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = admin_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if session.1 {
        return Ok(forbidden());
    }
    render_index(&state, session.0, "", false).await
}

pub async fn create_type(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    if let Some(response) = guard_admin(&state, &headers, &form).await? {
        return Ok(response);
    }
    let result = types::register_type(
        &state.pool,
        form.get("slug").map(String::as_str).unwrap_or(""),
        form.get("label").map(String::as_str).unwrap_or(""),
        form.contains_key("public"),
    )
    .await;
    finish_type_write(&state, &headers, &form, result).await
}

pub async fn create_field(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    if let Some(response) = guard_admin(&state, &headers, &form).await? {
        return Ok(response);
    }
    let result = types::add_field(
        &state.pool,
        form.get("type_slug").map(String::as_str).unwrap_or(""),
        form.get("key").map(String::as_str).unwrap_or(""),
        form.get("label").map(String::as_str).unwrap_or(""),
    )
    .await;
    finish_type_write(&state, &headers, &form, result).await
}

pub async fn create_taxonomy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    if let Some(response) = guard_admin(&state, &headers, &form).await? {
        return Ok(response);
    }
    let result = types::register_taxonomy(
        &state.pool,
        form.get("slug").map(String::as_str).unwrap_or(""),
        form.get("label").map(String::as_str).unwrap_or(""),
    )
    .await;
    finish_type_write(&state, &headers, &form, result).await
}

pub async fn list_items(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    let Some(kind) = types::find_type(&state.pool, &slug).await? else {
        return Ok(see_other("/admin/types"));
    };
    let items = content::list_admin(&state.pool, &kind.slug, None).await?;
    let html = TypeListTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "types",
        heading: kind.label,
        type_slug: kind.slug,
        items,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn new_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    edit_form(&state, &headers, &slug, None, "").await
}

pub async fn edit_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((slug, id)): Path<(String, i64)>,
) -> Result<Response, AppError> {
    edit_form(&state, &headers, &slug, Some(id), "").await
}

pub async fn save_new(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    save_item(&state, &headers, &slug, None, form).await
}

pub async fn save_existing(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((slug, id)): Path<(String, i64)>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Response, AppError> {
    save_item(&state, &headers, &slug, Some(id), form).await
}

async fn guard_admin(
    state: &AppState,
    headers: &HeaderMap,
    form: &HashMap<String, String>,
) -> Result<Option<Response>, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(Some(see_other("/admin/login")));
    };
    if !users::is_admin(&session.user) {
        return Ok(Some(forbidden()));
    }
    let csrf = form.get("csrf_token").map(String::as_str).unwrap_or("");
    if !csrf_ok(csrf, &session.csrf_token) {
        return Ok(Some(forbidden()));
    }
    Ok(None)
}

async fn finish_type_write(
    state: &AppState,
    headers: &HeaderMap,
    form: &HashMap<String, String>,
    result: Result<(), AppError>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let csrf = form.get("csrf_token").map(String::as_str).unwrap_or("");
    if !csrf_ok(csrf, &session.csrf_token) {
        return Ok(forbidden());
    }
    match result {
        Ok(()) => render_index(state, (session.user.login, session.csrf_token), "", true).await,
        Err(AppError::Invalid(msg)) => {
            render_index(state, (session.user.login, session.csrf_token), &msg, false).await
        }
        Err(err) => Err(err),
    }
}

async fn admin_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<((String, String), bool)>, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(None);
    };
    let forbidden = !users::is_admin(&session.user);
    Ok(Some(((session.user.login, session.csrf_token), forbidden)))
}

async fn render_index(
    state: &AppState,
    session: (String, String),
    error: &str,
    saved: bool,
) -> Result<Response, AppError> {
    let html = TypesTemplate {
        login: session.0,
        csrf_token: session.1,
        nav: "types",
        types: types::list_types(&state.pool).await?,
        taxonomies: types::list_taxonomies(&state.pool).await?,
        error: error.to_string(),
        saved,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

async fn edit_form(
    state: &AppState,
    headers: &HeaderMap,
    slug: &str,
    id: Option<i64>,
    error: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if types::find_type(&state.pool, slug).await?.is_none() {
        return Ok(see_other("/admin/types"));
    }
    let post = if let Some(id) = id {
        content::find_by_id(&state.pool, id).await?
    } else {
        None
    };
    let taxonomies = tax_fields(&state.pool, id).await?;
    let media_images: Vec<crate::media::Media> = crate::media::list(&state.pool)
        .await?
        .into_iter()
        .filter(|m| m.is_image())
        .collect();
    let featured_media_id = post
        .as_ref()
        .and_then(|post| post.featured_media_id)
        .unwrap_or(0);
    let featured_preview_url = if featured_media_id > 0 {
        media_images
            .iter()
            .find(|m| m.id == featured_media_id)
            .map(|m| m.url())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let seo_meta = if let Some(pid) = id {
        crate::seo::load(&state.pool, pid).await?
    } else {
        crate::seo::SeoMeta::default()
    };
    let html = TypeEditTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "types",
        heading: post
            .as_ref()
            .map(|post| format!("Edit {}", post.title))
            .unwrap_or_else(|| "New item".into()),
        action: match id {
            Some(id) => format!("/admin/types/{slug}/{id}"),
            None => format!("/admin/types/{slug}"),
        },
        title: post
            .as_ref()
            .map(|post| post.title.clone())
            .unwrap_or_default(),
        slug: post
            .as_ref()
            .map(|post| post.slug.clone())
            .unwrap_or_default(),
        body_markdown: post
            .as_ref()
            .map(|post| post.body_markdown.clone())
            .unwrap_or_default(),
        status: post
            .as_ref()
            .map(|post| post.status.clone())
            .unwrap_or_else(|| "draft".into()),
        featured_media_id,
        featured_preview_url,
        media_images,
        fields: types::fields_for(&state.pool, slug, id).await?,
        taxonomies,
        seo_title: seo_meta.title,
        seo_description: seo_meta.description,
        seo_og_image: seo_meta.og_image,
        seo_noindex: seo_meta.noindex,
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

async fn save_item(
    state: &AppState,
    headers: &HeaderMap,
    slug: &str,
    id: Option<i64>,
    form: HashMap<String, String>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    let csrf = form.get("csrf_token").map(String::as_str).unwrap_or("");
    if !csrf_ok(csrf, &session.csrf_token) {
        return Ok(forbidden());
    }
    if types::find_type(&state.pool, slug).await?.is_none() {
        return Ok(see_other("/admin/types"));
    }
    let title = form.get("title").map(String::as_str).unwrap_or("");
    let item_slug = form.get("slug").map(String::as_str).unwrap_or("");
    let body = form.get("body_markdown").map(String::as_str).unwrap_or("");
    let status = form.get("status").map(String::as_str).unwrap_or("draft");
    let existing = if let Some(id) = id {
        content::find_by_id(&state.pool, id).await?
    } else {
        None
    };
    let featured_media_id = match form.get("featured_media_id") {
        Some(raw) if raw.trim().is_empty() || raw.trim() == "0" => None,
        Some(raw) => raw.trim().parse::<i64>().ok().filter(|id| *id > 0),
        None => existing.as_ref().and_then(|post| post.featured_media_id),
    };
    match content::save(
        &state.pool,
        &state.data_dir,
        content::SaveInput {
            existing_id: id,
            author_id: session.user.id,
            post_type: slug,
            title,
            slug_input: item_slug,
            body_markdown: body,
            excerpt_input: "",
            status,
            scheduled_at: "",
            categories: "",
            tags: "",
            featured_media_id,
            parent_id: None,
            menu_order: existing.as_ref().map(|post| post.menu_order).unwrap_or(0),
            sticky: false,
            comments_open: existing.as_ref().is_none_or(|post| post.comments_open),
            password: None,
        },
    )
    .await
    {
        Ok(saved_id) => {
            for field in types::fields_for(&state.pool, slug, None).await? {
                let key = format!("field_{}", field.key);
                let value = form.get(&key).map(String::as_str).unwrap_or("");
                types::save_meta(&state.pool, saved_id, &field.key, value).await?;
            }
            for taxonomy in types::list_taxonomies(&state.pool).await? {
                let key = format!("tax_{}", taxonomy.slug);
                let value = form.get(&key).map(String::as_str).unwrap_or("");
                types::save_taxonomy_terms(&state.pool, saved_id, &taxonomy.slug, value).await?;
            }
            let _ = crate::seo::save(
                &state.pool,
                saved_id,
                &crate::seo::SeoMeta {
                    title: form.get("seo_title").cloned().unwrap_or_default(),
                    description: form.get("seo_description").cloned().unwrap_or_default(),
                    og_image: form.get("seo_og_image").cloned().unwrap_or_default(),
                    noindex: form.get("seo_noindex").map(String::as_str) == Some("1"),
                },
            )
            .await;
            Ok(see_other(&format!("/admin/types/{slug}")))
        }
        Err(AppError::Invalid(msg)) => edit_form(state, headers, slug, id, &msg).await,
        Err(err) => Err(err),
    }
}

async fn tax_fields(
    pool: &crate::db::Pool,
    post_id: Option<i64>,
) -> Result<Vec<TaxField>, AppError> {
    let mut out = Vec::new();
    for taxonomy in types::list_taxonomies(pool).await? {
        let value = if let Some(post_id) = post_id {
            content::term_names(pool, post_id, &taxonomy.slug).await?
        } else {
            String::new()
        };
        out.push(TaxField {
            slug: taxonomy.slug,
            label: taxonomy.label,
            value,
        });
    }
    Ok(out)
}
