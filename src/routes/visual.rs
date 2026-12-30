use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::content;
use crate::error::AppError;
use crate::media;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;
use crate::visual;

#[derive(Template)]
#[template(path = "admin_visual.html")]
struct EditorTemplate {
    title: String,
    post_id: i64,
    csrf_token: String,
    back_href: String,
    preview_href: String,
    doc_url: String,
    export_url: String,
    widgets: String,
    icons_json: String,
    post_types_json: String,
    starters_json: String,
    saved_templates_json: String,
}

#[derive(Template)]
#[template(path = "admin_visual_library.html")]
struct LibraryTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    enabled: bool,
    starters: Vec<String>,
    templates: Vec<(i64, String, String)>,
    locations: Vec<(String, String)>,
    assignments: Vec<(String, i64, String)>,
    forms: Vec<(i64, String, String)>,
}

#[derive(Deserialize)]
pub struct DocumentBody {
    csrf_token: String,
    document: serde_json::Value,
}

#[derive(Deserialize)]
pub struct TemplateBody {
    csrf_token: String,
    name: String,
    kind: String,
    document: serde_json::Value,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct ExportQuery {
    #[serde(default)]
    format: String,
    #[serde(default)]
    download: String,
}

#[derive(Deserialize)]
pub struct ExportLiveBody {
    csrf_token: String,
    #[serde(default)]
    format: String,
    document: serde_json::Value,
}

#[derive(Deserialize)]
pub struct AssignForm {
    csrf_token: String,
    location: String,
    template_id: String,
}

#[derive(Deserialize)]
pub struct UnassignForm {
    csrf_token: String,
    location: String,
}

#[derive(Deserialize)]
pub struct RenameTemplateForm {
    csrf_token: String,
    name: String,
}

struct StudioPage {
    csrf_token: String,
    post_id: i64,
    title: String,
    back_href: String,
    preview_href: String,
    doc_url: String,
    export_url: String,
}

async fn render_studio_html(state: &AppState, page: StudioPage) -> Result<Response, AppError> {
    let starters: Vec<serde_json::Value> = rustpress_visual_editor::starter_templates()
        .into_iter()
        .filter_map(|(name, kind, raw)| {
            let doc: serde_json::Value = serde_json::from_str(raw).ok()?;
            Some(serde_json::json!({
                "name": name,
                "kind": kind,
                "document": doc,
            }))
        })
        .collect();
    let starters_json = serde_json::to_string(&starters)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c");
    let saved_templates: Vec<serde_json::Value> = visual::list_templates_full(&state.pool)
        .await?
        .into_iter()
        .filter_map(|(tid, name, kind, raw)| {
            let doc: serde_json::Value = serde_json::from_str(&raw).ok()?;
            Some(serde_json::json!({
                "id": tid,
                "name": name,
                "kind": kind,
                "document": doc,
            }))
        })
        .collect();
    let saved_templates_json = serde_json::to_string(&saved_templates)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c");
    let mut post_types = vec![
        serde_json::json!({ "slug": "post", "label": "Posts" }),
        serde_json::json!({ "slug": "page", "label": "Pages" }),
    ];
    for pt in crate::types::list_types(&state.pool).await? {
        if pt.public {
            post_types.push(serde_json::json!({ "slug": pt.slug, "label": pt.label }));
        }
    }
    post_types.push(serde_json::json!({ "slug": "all", "label": "All Published Content" }));
    let post_types_json = serde_json::to_string(&post_types)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c");
    let html = EditorTemplate {
        title: page.title,
        post_id: page.post_id,
        csrf_token: page.csrf_token,
        back_href: page.back_href,
        preview_href: page.preview_href,
        doc_url: page.doc_url,
        export_url: page.export_url,
        widgets: rustpress_visual_editor::catalog_json(),
        icons_json: rustpress_visual_editor::icon_catalog_json().replace('<', "\\u003c"),
        post_types_json,
        starters_json,
        saved_templates_json,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn editor(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some((session, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !visual::enabled(&state.pool).await? {
        return Ok(see_other(&format!(
            "/admin/{}s/{}",
            post.post_type, post.id
        )));
    }
    render_studio_html(
        &state,
        StudioPage {
            csrf_token: session.csrf_token,
            post_id: post.id,
            title: post.title,
            back_href: format!("/admin/{}s/{}", post.post_type, post.id),
            preview_href: format!("/admin/visual/{}/preview", post.id),
            doc_url: format!("/admin/visual/{}/document", post.id),
            export_url: format!("/admin/visual/{}/export", post.id),
        },
    )
    .await
}

pub async fn edit_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let Some((tid, name, kind, _)) = visual::load_template(&state.pool, id).await? else {
        return Ok(see_other("/admin/visual"));
    };
    render_studio_html(
        &state,
        StudioPage {
            csrf_token: session.csrf_token,
            post_id: tid,
            title: format!("{name} ({kind})"),
            back_href: "/admin/visual".into(),
            preview_href: "/".into(),
            doc_url: format!("/admin/visual/templates/{tid}/document"),
            export_url: String::new(),
        },
    )
    .await
}

pub async fn get_template_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let Some((_, _, _, doc)) = visual::load_template(&state.pool, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(axum::Json(serde_json::json!({ "document": doc })).into_response())
}

pub async fn save_template_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    axum::Json(body): axum::Json<DocumentBody>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if !users::is_admin(&session.user) || !csrf_ok(&body.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    visual::update_template(&state.pool, id, &body.document.to_string()).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn rename_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<RenameTemplateForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    visual::rename_template(&state.pool, id, &form.name).await?;
    Ok(see_other("/admin/visual"))
}

pub async fn delete_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    visual::delete_template(&state.pool, id).await?;
    Ok(see_other("/admin/visual"))
}

pub async fn unassign(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<UnassignForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    visual::unassign(&state.pool, &form.location).await?;
    Ok(see_other("/admin/visual"))
}

pub async fn get_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some((_, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    let document = visual::load_document(&state.pool, post.id)
        .await?
        .unwrap_or_else(rustpress_visual_editor::empty);
    Ok(axum::Json(serde_json::json!({ "document": document })).into_response())
}

pub async fn save_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    axum::Json(body): axum::Json<DocumentBody>,
) -> Result<Response, AppError> {
    let Some((session, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&body.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let raw = body.document.to_string();
    visual::save_document(&state.pool, post.id, &raw).await?;
    crate::activity::record(
        &state.pool,
        &session.user.login,
        "rusto.save",
        &format!(
            "Saved Rusto visual document for #{} ({})",
            post.id, post.title
        ),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn export_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, AppError> {
    let Some((_, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    let doc = visual::load_document(&state.pool, post.id)
        .await?
        .unwrap_or_else(rustpress_visual_editor::empty);
    render_export(&state, &post, &doc, &query.format, query.download == "1").await
}

pub async fn export_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    axum::Json(body): axum::Json<ExportLiveBody>,
) -> Result<Response, AppError> {
    let Some((session, post)) = editable(&state, &headers, id).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if !csrf_ok(&body.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let doc =
        rustpress_visual_editor::parse(&body.document.to_string()).map_err(AppError::Invalid)?;
    render_export(&state, &post, &doc, &body.format, false).await
}

async fn render_export(
    state: &AppState,
    post: &content::Post,
    doc: &rustpress_visual_editor::Document,
    format: &str,
    download: bool,
) -> Result<Response, AppError> {
    let slug = if post.slug.is_empty() {
        format!("screen-{}", post.id)
    } else {
        post.slug.clone()
    };
    let (content_type, ext, body) = match format {
        "react-native" | "rn" | "tsx" => (
            "text/plain; charset=utf-8",
            "tsx",
            rustpress_visual_editor::export_react_native(doc, &post.title),
        ),
        "json" => (
            "application/json; charset=utf-8",
            "json",
            serde_json::to_string_pretty(doc).map_err(|e| AppError::Template(e.to_string()))?,
        ),
        _ => (
            "text/html; charset=utf-8",
            "html",
            visual::export_html(&state.pool, post, doc).await?,
        ),
    };
    let mut response = ([(header::CONTENT_TYPE, content_type)], body).into_response();
    if download {
        let disp = format!("attachment; filename=\"{slug}.{ext}\"");
        if let Ok(val) = disp.parse() {
            response
                .headers_mut()
                .insert(header::CONTENT_DISPOSITION, val);
        }
    }
    Ok(response)
}

pub async fn preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some((_, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    let rendered = visual::render_post(&state.pool, &post)
        .await?
        .unwrap_or_default();
    let html = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Preview · {}</title><link rel=\"stylesheet\" href=\"/static/visual-editor.css\"><link rel=\"stylesheet\" href=\"/admin/visual/{}/preview.css\"></head><body>{}<script src=\"/static/visual-editor.js\" defer></script></body></html>",
        rustpress_visual_editor::escape(&post.title),
        post.id,
        rendered.html
    );
    Ok(Html(html).into_response())
}

pub async fn preview_css(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some((_, post)) = editable(&state, &headers, id).await? else {
        return Ok(see_other("/admin/login"));
    };
    let css = visual::render_post(&state.pool, &post)
        .await?
        .map(|rendered| rendered.css)
        .unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "text/css; charset=utf-8")], css).into_response())
}

pub async fn public_css(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if post.status != "published" {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let css = visual::render_post(&state.pool, &post)
        .await?
        .map(|rendered| rendered.css)
        .unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "text/css; charset=utf-8")], css).into_response())
}

pub async fn theme_css(State(state): State<AppState>) -> Result<Response, AppError> {
    let css = visual::theme_css(&state.pool).await?;
    Ok(([(header::CONTENT_TYPE, "text/css; charset=utf-8")], css).into_response())
}

pub async fn media_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    let items: Vec<serde_json::Value> = media::list(&state.pool)
        .await?
        .into_iter()
        .filter(|item| item.is_image())
        .map(|item| {
            serde_json::json!({
                "url": item.url(),
                "name": item.original_name,
            })
        })
        .collect();
    Ok(axum::Json(items).into_response())
}

pub async fn library(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    library_html(&state, &session).await
}

pub async fn list_templates_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if !users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    let items: Vec<serde_json::Value> = visual::list_templates_full(&state.pool)
        .await?
        .into_iter()
        .filter_map(|(tid, name, kind, raw)| {
            let doc: serde_json::Value = serde_json::from_str(&raw).ok()?;
            Some(serde_json::json!({
                "id": tid,
                "name": name,
                "kind": kind,
                "document": doc,
            }))
        })
        .collect();
    Ok(axum::Json(items).into_response())
}

pub async fn save_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<TemplateBody>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_write_posts(&session.user) || !csrf_ok(&body.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    visual::save_template(
        &state.pool,
        &body.name,
        &body.kind,
        &body.document.to_string(),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn install_starters(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    for (name, kind, document) in rustpress_visual_editor::starter_templates() {
        visual::save_template(&state.pool, name, kind, document).await?;
    }
    Ok(see_other("/admin/visual"))
}

pub async fn assign(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<AssignForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let template_id = form
        .template_id
        .trim()
        .parse::<i64>()
        .map_err(|_| AppError::Invalid("Enter a template id.".into()))?;
    visual::assign(&state.pool, &form.location, template_id).await?;
    Ok(see_other("/admin/visual"))
}

pub async fn submit_form(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    if !visual::enabled(&state.pool).await? {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let key = crate::routes::operate::client_key(&headers);
    if !state.limits.allow(
        "visual-form",
        &key,
        crate::limits::COMMENT_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let post_id = form
        .iter()
        .find(|(name, _)| name == "post_id")
        .and_then(|(_, value)| value.parse::<i64>().ok())
        .unwrap_or(0);
    let payload = form
        .iter()
        .filter(|(name, _)| name != "post_id" && name != "element_id")
        .map(|(name, value)| format!("{name}: {value}"))
        .collect::<Vec<_>>()
        .join("\n");
    visual::save_form(&state.pool, post_id, &payload).await?;
    let wants_json = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("application/json"));
    if wants_json {
        return Ok(axum::Json(serde_json::json!({
            "ok": true,
            "message": "Thank you! Your message has been received."
        }))
        .into_response());
    }
    Ok(Html("<!DOCTYPE html><html lang=\"en\"><body><p>Thanks. The form was sent.</p><p><a href=\"/\">Back</a></p></body></html>".to_string()).into_response())
}

pub async fn editor_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        rustpress_visual_editor::EDITOR_CSS,
    )
}

pub async fn editor_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        rustpress_visual_editor::EDITOR_JS,
    )
}

pub async fn public_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        rustpress_visual_editor::PUBLIC_JS,
    )
}

pub async fn public_asset_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        rustpress_visual_editor::PUBLIC_CSS,
    )
}

async fn library_html(state: &AppState, session: &users::Session) -> Result<Response, AppError> {
    let mut locations = vec![
        ("header".into(), "Header".into()),
        ("footer".into(), "Footer".into()),
        ("single".into(), "Single post (default)".into()),
        ("page".into(), "Page (default)".into()),
        ("archive".into(), "Archive".into()),
    ];
    for pt in crate::types::list_types(&state.pool).await? {
        if pt.public {
            locations.push((
                format!("single:{}", pt.slug),
                format!("Single: {} (single:{})", pt.label, pt.slug),
            ));
        }
    }
    let html = LibraryTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "visual",
        enabled: visual::enabled(&state.pool).await?,
        starters: rustpress_visual_editor::starter_templates()
            .into_iter()
            .map(|(name, kind, _)| format!("{name} ({kind})"))
            .collect(),
        templates: visual::list_templates(&state.pool).await?,
        locations,
        assignments: visual::list_assignments(&state.pool).await?,
        forms: visual::list_forms(&state.pool).await?,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

async fn editable(
    state: &AppState,
    headers: &HeaderMap,
    id: i64,
) -> Result<Option<(users::Session, content::Post)>, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(None);
    };
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(None);
    };
    if !users::can_write_posts(&session.user) || !content::can_edit(&session.user, post.author_id) {
        return Ok(None);
    }
    if post.post_type == "page" && !users::can_manage_pages(&session.user) {
        return Ok(None);
    }
    Ok(Some((session, post)))
}
