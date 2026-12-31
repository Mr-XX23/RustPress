use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::content::{self, Post, Revision};
use crate::error::AppError;
use crate::media::{self, Media};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

struct ListRow {
    id: i64,
    post_type: String,
    status: String,
    title: String,
    slug: String,
    href: String,
    preview_href: String,
    parent_title: String,
    menu_order: i64,
}

#[derive(Template)]
#[template(path = "admin_list.html")]
struct ListTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    new_href: String,
    list_href: String,
    bulk_href: String,
    status: String,
    q: String,
    filtered: bool,
    show_tree: bool,
    can_publish: bool,
    visual_enabled: bool,
    items: Vec<ListRow>,
    page: usize,
    total_pages: usize,
    prev_href: String,
    next_href: String,
}

#[derive(Template)]
#[template(path = "admin_edit.html")]
struct EditTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    action: String,
    title: String,
    slug: String,
    body_markdown: String,
    excerpt: String,
    status: String,
    scheduled_at: String,
    error: String,
    show_terms: bool,
    categories: String,
    tags: String,
    media: Vec<Media>,
    revisions: Vec<Revision>,
    editing: bool,
    post_id: i64,
    autosave_at: String,
    autosave_title: String,
    autosave_body: String,
    autosave_excerpt: String,
    can_publish: bool,
    featured_media_id: i64,
    show_page_tree: bool,
    parent_id: i64,
    menu_order: i64,
    pages: Vec<Post>,
    show_sticky: bool,
    sticky: bool,
    comments_closed: bool,
    has_password: bool,
    plugin_editor: String,
    visual_href: String,
    preview_href: String,
    view_href: String,
    seo_title: String,
    seo_description: String,
    seo_og_image: String,
    seo_noindex: bool,
}

#[derive(Deserialize)]
pub struct PostForm {
    csrf_token: String,
    title: String,
    slug: String,
    body_markdown: String,
    #[serde(default)]
    excerpt: String,
    status: String,
    #[serde(default)]
    scheduled_at: String,
    #[serde(default)]
    categories: String,
    #[serde(default)]
    tags: String,
    #[serde(default)]
    featured_media_id: String,
    #[serde(default)]
    parent_id: String,
    #[serde(default)]
    menu_order: String,
    #[serde(default)]
    sticky: String,
    #[serde(default)]
    comments_closed: String,
    #[serde(default)]
    post_password: String,
    #[serde(default)]
    clear_password: String,
    #[serde(default)]
    seo_title: String,
    #[serde(default)]
    seo_description: String,
    #[serde(default)]
    seo_og_image: String,
    #[serde(default)]
    seo_noindex: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct QuickEditForm {
    csrf_token: String,
    title: String,
    slug: String,
    status: String,
}

#[derive(Deserialize)]
pub struct AutosaveForm {
    csrf_token: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body_markdown: String,
    #[serde(default)]
    excerpt: String,
}

#[derive(Serialize, Deserialize)]
struct AutosaveDraft {
    title: String,
    body_markdown: String,
    excerpt: String,
    saved_at: String,
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    status: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: Option<usize>,
}

pub async fn list_posts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Response, AppError> {
    list_kind(state, headers, query, "post", "posts", "Posts").await
}

pub async fn list_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Response, AppError> {
    list_kind(state, headers, query, "page", "pages", "Pages").await
}

pub async fn bulk_posts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    bulk_kind(state, headers, pairs, "post", "/admin/posts").await
}

pub async fn bulk_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    bulk_kind(state, headers, pairs, "page", "/admin/pages").await
}

pub async fn new_post(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    new_kind(state, headers, "posts", "New post", "/admin/posts").await
}

pub async fn new_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    new_kind(state, headers, "pages", "New page", "/admin/pages").await
}

pub async fn create_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<PostForm>,
) -> Result<Response, AppError> {
    create_kind(state, headers, form, "post", "posts", "/admin/posts").await
}

pub async fn create_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<PostForm>,
) -> Result<Response, AppError> {
    create_kind(state, headers, form, "page", "pages", "/admin/pages").await
}

pub async fn edit_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    edit_kind(state, headers, id, "post", "posts").await
}

pub async fn edit_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    edit_kind(state, headers, id, "page", "pages").await
}

pub async fn update_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PostForm>,
) -> Result<Response, AppError> {
    update_kind(state, headers, id, form, "post", "posts", "/admin/posts").await
}

pub async fn update_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<PostForm>,
) -> Result<Response, AppError> {
    update_kind(state, headers, id, form, "page", "pages", "/admin/pages").await
}

pub async fn quick_edit_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<QuickEditForm>,
) -> Result<Response, AppError> {
    quick_edit_kind(state, headers, id, form, "post", "/admin/posts").await
}

pub async fn quick_edit_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<QuickEditForm>,
) -> Result<Response, AppError> {
    quick_edit_kind(state, headers, id, form, "page", "/admin/pages").await
}

pub async fn autosave_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<AutosaveForm>,
) -> Result<Response, AppError> {
    autosave_kind(state, headers, id, form, "post").await
}

pub async fn autosave_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<AutosaveForm>,
) -> Result<Response, AppError> {
    autosave_kind(state, headers, id, form, "page").await
}

pub async fn trash_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    trash_kind(state, headers, id, form, "post", "/admin/posts").await
}

pub async fn trash_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    trash_kind(state, headers, id, form, "page", "/admin/pages").await
}

pub async fn untrash_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    untrash_kind(state, headers, id, form, "post", "/admin/posts").await
}

pub async fn untrash_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    untrash_kind(state, headers, id, form, "page", "/admin/pages").await
}

pub async fn delete_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    delete_kind(
        state,
        headers,
        id,
        form,
        "post",
        "/admin/posts?status=trash",
    )
    .await
}

pub async fn delete_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    delete_kind(
        state,
        headers,
        id,
        form,
        "page",
        "/admin/pages?status=trash",
    )
    .await
}

pub async fn preview_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    preview_kind(state, headers, id, "post").await
}

pub async fn preview_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    preview_kind(state, headers, id, "page").await
}

pub async fn restore_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, revision_id)): Path<(i64, i64)>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    restore_kind(state, headers, id, revision_id, form, "post").await
}

pub async fn restore_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, revision_id)): Path<(i64, i64)>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    restore_kind(state, headers, id, revision_id, form, "page").await
}

async fn list_kind(
    state: AppState,
    headers: HeaderMap,
    query: ListQuery,
    post_type: &str,
    nav: &'static str,
    heading: &str,
) -> Result<Response, AppError> {
    let new_href = format!("/admin/{nav}/new");
    let list_href = format!("/admin/{nav}");
    let bulk_href = format!("/admin/{nav}/bulk");
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let author_id = if matches!(session.user.role.as_str(), "author" | "contributor") {
        Some(session.user.id)
    } else {
        None
    };
    let status = list_status(&query.status).to_string();
    let q = query.q.trim().to_string();
    let mut posts = content::list_admin(&state.pool, post_type, author_id).await?;
    if !status.is_empty() {
        posts.retain(|post| post.status == status);
    } else {
        posts.retain(|post| post.status != "trash");
    }
    if !q.is_empty() {
        let needle = q.to_ascii_lowercase();
        posts.retain(|post| {
            post.title.to_ascii_lowercase().contains(&needle)
                || post.slug.to_ascii_lowercase().contains(&needle)
        });
    }
    const PER_PAGE: usize = 20;
    let total_pages = posts.len().div_ceil(PER_PAGE).max(1);
    let page = query.page.unwrap_or(1).clamp(1, total_pages);
    let start = (page - 1) * PER_PAGE;
    let end = (start + PER_PAGE).min(posts.len());
    let page_posts = if start < posts.len() {
        posts.drain(start..end).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let style = crate::settings::permalink_style(&state.pool).await?;
    let mut items = Vec::new();
    for post in page_posts {
        items.push(ListRow {
            parent_title: content::parent_title(&state.pool, post.parent_id).await?,
            href: content::permalink(&style, &post),
            preview_href: format!("/admin/{}s/{}/preview", post.post_type, post.id),
            id: post.id,
            post_type: post.post_type,
            status: post.status,
            title: post.title,
            slug: post.slug,
            menu_order: post.menu_order,
        });
    }
    let prev_href = if page > 1 {
        admin_list_url(&list_href, &status, &q, page - 1)
    } else {
        String::new()
    };
    let next_href = if page < total_pages {
        admin_list_url(&list_href, &status, &q, page + 1)
    } else {
        String::new()
    };
    let can_publish = crate::users::can_publish(&session.user);
    let visual_enabled = crate::visual::enabled(&state.pool).await?;
    html(ListTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav,
        heading: heading.into(),
        new_href,
        list_href,
        bulk_href,
        filtered: !status.is_empty() || !q.is_empty(),
        status,
        q,
        show_tree: post_type == "page",
        can_publish,
        visual_enabled,
        items,
        page,
        total_pages,
        prev_href,
        next_href,
    })
}

fn admin_list_url(list_href: &str, status: &str, q: &str, page: usize) -> String {
    let mut params = Vec::new();
    if !status.is_empty() {
        params.push(format!("status={status}"));
    }
    if !q.is_empty() {
        params.push(format!("q={}", urlencoding_simple(q)));
    }
    if page > 1 {
        params.push(format!("page={page}"));
    }
    if params.is_empty() {
        list_href.to_string()
    } else {
        format!("{list_href}?{}", params.join("&"))
    }
}

fn urlencoding_simple(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

async fn page_choices(pool: &crate::db::Pool, editing_id: i64) -> Result<Vec<Post>, AppError> {
    Ok(content::list_admin(pool, "page", None)
        .await?
        .into_iter()
        .filter(|page| page.status != "trash" && page.id != editing_id)
        .collect())
}

async fn new_kind(
    state: AppState,
    headers: HeaderMap,
    nav: &'static str,
    heading: &str,
    action: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if nav == "pages" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let can_publish = crate::users::can_publish(&session.user);
    edit_html(
        &state,
        EditTemplate {
            login: session.user.login,
            csrf_token: session.csrf_token,
            nav,
            heading: heading.into(),
            action: action.into(),
            title: String::new(),
            slug: String::new(),
            body_markdown: String::new(),
            excerpt: String::new(),
            status: "draft".into(),
            scheduled_at: String::new(),
            error: String::new(),
            show_terms: nav == "posts",
            categories: String::new(),
            tags: String::new(),
            media: media::list(&state.pool).await?,
            revisions: Vec::new(),
            editing: false,
            post_id: 0,
            autosave_at: String::new(),
            autosave_title: String::new(),
            autosave_body: String::new(),
            autosave_excerpt: String::new(),
            can_publish,
            featured_media_id: 0,
            show_page_tree: nav == "pages",
            parent_id: 0,
            menu_order: 0,
            pages: page_choices(&state.pool, 0).await?,
            show_sticky: nav == "posts",
            sticky: false,
            comments_closed: false,
            has_password: false,
            plugin_editor: String::new(),
            visual_href: String::new(),
            preview_href: String::new(),
            view_href: String::new(),
            seo_title: String::new(),
            seo_description: String::new(),
            seo_og_image: String::new(),
            seo_noindex: false,
        },
    )
    .await
}

async fn create_kind(
    state: AppState,
    headers: HeaderMap,
    form: PostForm,
    post_type: &str,
    nav: &'static str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let menu_order = match content::parse_menu_order(&form.menu_order) {
        Ok(value) => value,
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            return edit_html(
                &state,
                EditTemplate {
                    login: session.user.login,
                    csrf_token: session.csrf_token,
                    nav,
                    heading: format!("New {post_type}"),
                    action: list_href.into(),
                    title: form.title,
                    slug: form.slug,
                    body_markdown: form.body_markdown,
                    excerpt: form.excerpt,
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: Vec::new(),
                    editing: false,
                    post_id: 0,
                    autosave_at: String::new(),
                    autosave_title: String::new(),
                    autosave_body: String::new(),
                    autosave_excerpt: String::new(),
                    can_publish,
                    featured_media_id: content::parse_optional_id(&form.featured_media_id)
                        .unwrap_or(0),
                    show_page_tree: nav == "pages",
                    parent_id: content::parse_optional_id(&form.parent_id).unwrap_or(0),
                    menu_order: 0,
                    pages: page_choices(&state.pool, 0).await?,
                    show_sticky: nav == "posts",
                    sticky: form.sticky == "1",
                    comments_closed: form.comments_closed == "1",
                    has_password: false,
                    plugin_editor: String::new(),
                    visual_href: String::new(),
                    preview_href: String::new(),
                    view_href: String::new(),
                    seo_title: form.seo_title,
                    seo_description: form.seo_description,
                    seo_og_image: form.seo_og_image,
                    seo_noindex: form.seo_noindex == "1",
                },
            )
            .await;
        }
        Err(err) => return Err(err),
    };
    match content::save(
        &state.pool,
        &state.data_dir,
        content::SaveInput {
            existing_id: None,
            author_id: session.user.id,
            post_type,
            title: &form.title,
            slug_input: &form.slug,
            body_markdown: &form.body_markdown,
            excerpt_input: &form.excerpt,
            status: &form.status,
            scheduled_at: &form.scheduled_at,
            categories: &form.categories,
            tags: &form.tags,
            featured_media_id: content::parse_optional_id(&form.featured_media_id),
            parent_id: content::parse_optional_id(&form.parent_id),
            menu_order,
            sticky: form.sticky == "1",
            comments_open: form.comments_closed != "1",
            password: password_change(&form),
        },
    )
    .await
    {
        Ok(saved_id) => {
            let _ = crate::seo::save(
                &state.pool,
                saved_id,
                &crate::seo::SeoMeta {
                    title: form.seo_title.clone(),
                    description: form.seo_description.clone(),
                    og_image: form.seo_og_image.clone(),
                    noindex: form.seo_noindex == "1",
                },
            )
            .await;
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "post.save",
                &format!("Created {post_type} #{saved_id}: {}", form.title.trim()),
            )
            .await;
            Ok(see_other(list_href))
        }
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            edit_html(
                &state,
                EditTemplate {
                    login: session.user.login,
                    csrf_token: session.csrf_token,
                    nav,
                    heading: format!("New {post_type}"),
                    action: list_href.into(),
                    title: form.title,
                    slug: form.slug,
                    body_markdown: form.body_markdown,
                    excerpt: form.excerpt,
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: Vec::new(),
                    editing: false,
                    post_id: 0,
                    autosave_at: String::new(),
                    autosave_title: String::new(),
                    autosave_body: String::new(),
                    autosave_excerpt: String::new(),
                    can_publish,
                    featured_media_id: content::parse_optional_id(&form.featured_media_id)
                        .unwrap_or(0),
                    show_page_tree: nav == "pages",
                    parent_id: content::parse_optional_id(&form.parent_id).unwrap_or(0),
                    menu_order: content::parse_menu_order(&form.menu_order).unwrap_or(0),
                    pages: page_choices(&state.pool, 0).await?,
                    show_sticky: nav == "posts",
                    sticky: form.sticky == "1",
                    comments_closed: form.comments_closed == "1",
                    has_password: false,
                    plugin_editor: String::new(),
                    visual_href: String::new(),
                    preview_href: String::new(),
                    view_href: String::new(),
                    seo_title: form.seo_title,
                    seo_description: form.seo_description,
                    seo_og_image: form.seo_og_image,
                    seo_noindex: form.seo_noindex == "1",
                },
            )
            .await
        }
        Err(err) => Err(err),
    }
}

async fn edit_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    post_type: &str,
    nav: &'static str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other("/admin"));
    };
    if post.post_type != post_type {
        return Ok(see_other("/admin"));
    }
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    let categories = content::term_names(&state.pool, post.id, "category").await?;
    let tags = content::term_names(&state.pool, post.id, "tag").await?;
    let can_publish = crate::users::can_publish(&session.user);
    let has_password = post.password_protected();
    let preview_href = format!("/admin/{post_type}s/{id}/preview");
    let view_href = if post.status == "published" {
        let style = crate::settings::permalink_style(&state.pool).await?;
        content::permalink(&style, &post)
    } else {
        String::new()
    };
    let autosave = load_autosave(&state.pool, id).await;
    let (autosave_at, autosave_title, autosave_body, autosave_excerpt) = match autosave {
        Some(draft) => (
            draft.saved_at,
            draft.title,
            draft.body_markdown,
            draft.excerpt,
        ),
        None => (String::new(), String::new(), String::new(), String::new()),
    };
    edit_html(
        &state,
        EditTemplate {
            login: session.user.login,
            csrf_token: session.csrf_token,
            nav,
            heading: format!("Edit {}", post.title),
            action: format!("/admin/{post_type}s/{id}"),
            title: post.title,
            slug: post.slug,
            body_markdown: post.body_markdown,
            excerpt: post.excerpt,
            status: post.status,
            scheduled_at: crate::jobs::schedule_input_value(
                &content::scheduled_at(&state.pool, post.id).await?,
            ),
            error: String::new(),
            show_terms: nav == "posts",
            categories,
            tags,
            media: media::list(&state.pool).await?,
            revisions: content::list_revisions(&state.pool, post.id).await?,
            editing: true,
            post_id: id,
            autosave_at,
            autosave_title,
            autosave_body,
            autosave_excerpt,
            can_publish,
            featured_media_id: post.featured_media_id.unwrap_or(0),
            show_page_tree: nav == "pages",
            parent_id: post.parent_id.unwrap_or(0),
            menu_order: post.menu_order,
            pages: page_choices(&state.pool, post.id).await?,
            show_sticky: nav == "posts",
            sticky: post.sticky,
            comments_closed: !post.comments_open,
            has_password,
            plugin_editor: String::new(),
            visual_href: if crate::visual::enabled(&state.pool).await? {
                format!("/admin/visual/{id}")
            } else {
                String::new()
            },
            preview_href,
            view_href,
            seo_title: String::new(),
            seo_description: String::new(),
            seo_og_image: String::new(),
            seo_noindex: false,
        },
    )
    .await
}

async fn update_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: PostForm,
    post_type: &str,
    nav: &'static str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other(list_href));
    };
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    let menu_order = match content::parse_menu_order(&form.menu_order) {
        Ok(value) => value,
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            return edit_html(
                &state,
                EditTemplate {
                    login: session.user.login,
                    csrf_token: session.csrf_token,
                    nav,
                    heading: format!("Edit {}", form.title),
                    action: format!("/admin/{post_type}s/{id}"),
                    title: form.title,
                    slug: form.slug,
                    body_markdown: form.body_markdown,
                    excerpt: form.excerpt,
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: content::list_revisions(&state.pool, id).await?,
                    editing: true,
                    post_id: id,
                    autosave_at: String::new(),
                    autosave_title: String::new(),
                    autosave_body: String::new(),
                    autosave_excerpt: String::new(),
                    can_publish,
                    featured_media_id: content::parse_optional_id(&form.featured_media_id)
                        .unwrap_or(0),
                    show_page_tree: nav == "pages",
                    parent_id: content::parse_optional_id(&form.parent_id).unwrap_or(0),
                    menu_order: 0,
                    pages: page_choices(&state.pool, id).await?,
                    show_sticky: nav == "posts",
                    sticky: form.sticky == "1",
                    comments_closed: form.comments_closed == "1",
                    has_password: post.password_protected(),
                    plugin_editor: String::new(),
                    visual_href: String::new(),
                    preview_href: format!("/admin/{post_type}s/{id}/preview"),
                    view_href: String::new(),
                    seo_title: form.seo_title,
                    seo_description: form.seo_description,
                    seo_og_image: form.seo_og_image,
                    seo_noindex: form.seo_noindex == "1",
                },
            )
            .await;
        }
        Err(err) => return Err(err),
    };
    match content::save(
        &state.pool,
        &state.data_dir,
        content::SaveInput {
            existing_id: Some(id),
            author_id: session.user.id,
            post_type,
            title: &form.title,
            slug_input: &form.slug,
            body_markdown: &form.body_markdown,
            excerpt_input: &form.excerpt,
            status: &form.status,
            scheduled_at: &form.scheduled_at,
            categories: &form.categories,
            tags: &form.tags,
            featured_media_id: content::parse_optional_id(&form.featured_media_id),
            parent_id: content::parse_optional_id(&form.parent_id),
            menu_order,
            sticky: form.sticky == "1",
            comments_open: form.comments_closed != "1",
            password: password_change(&form),
        },
    )
    .await
    {
        Ok(_) => {
            let _ = crate::seo::save(
                &state.pool,
                id,
                &crate::seo::SeoMeta {
                    title: form.seo_title.clone(),
                    description: form.seo_description.clone(),
                    og_image: form.seo_og_image.clone(),
                    noindex: form.seo_noindex == "1",
                },
            )
            .await;
            clear_autosave(&state.pool, id).await;
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "post.save",
                &format!("Updated {post_type} #{id}: {}", form.title.trim()),
            )
            .await;
            Ok(see_other(list_href))
        }
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            edit_html(
                &state,
                EditTemplate {
                    login: session.user.login,
                    csrf_token: session.csrf_token,
                    nav,
                    heading: format!("Edit {}", form.title),
                    action: format!("/admin/{post_type}s/{id}"),
                    title: form.title,
                    slug: form.slug,
                    body_markdown: form.body_markdown,
                    excerpt: form.excerpt,
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: content::list_revisions(&state.pool, id).await?,
                    editing: true,
                    post_id: id,
                    autosave_at: String::new(),
                    autosave_title: String::new(),
                    autosave_body: String::new(),
                    autosave_excerpt: String::new(),
                    can_publish,
                    featured_media_id: content::parse_optional_id(&form.featured_media_id)
                        .unwrap_or(0),
                    show_page_tree: nav == "pages",
                    parent_id: content::parse_optional_id(&form.parent_id).unwrap_or(0),
                    menu_order: content::parse_menu_order(&form.menu_order).unwrap_or(0),
                    pages: page_choices(&state.pool, id).await?,
                    show_sticky: nav == "posts",
                    sticky: form.sticky == "1",
                    comments_closed: form.comments_closed == "1",
                    has_password: post.password_protected() && form.clear_password != "1",
                    plugin_editor: String::new(),
                    visual_href: String::new(),
                    preview_href: format!("/admin/{post_type}s/{id}/preview"),
                    view_href: String::new(),
                    seo_title: form.seo_title,
                    seo_description: form.seo_description,
                    seo_og_image: form.seo_og_image,
                    seo_noindex: form.seo_noindex == "1",
                },
            )
            .await
        }
        Err(err) => Err(err),
    }
}

async fn restore_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    revision_id: i64,
    form: CsrfForm,
    post_type: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other("/admin"));
    };
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    match content::restore_revision(&state.pool, id, revision_id, session.user.id).await {
        Ok(()) => Ok(see_other(&format!("/admin/{post_type}s/{id}"))),
        Err(AppError::Invalid(_)) => Ok(see_other(&format!("/admin/{post_type}s/{id}"))),
        Err(err) => Err(err),
    }
}

async fn trash_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: CsrfForm,
    post_type: &str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other(list_href));
    };
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    content::move_to_trash(&state.pool, id).await?;
    crate::activity::record(
        &state.pool,
        &session.user.login,
        "post.trash",
        &format!("Trashed {post_type} #{id}: {}", post.title),
    )
    .await;
    Ok(see_other(list_href))
}

async fn untrash_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: CsrfForm,
    post_type: &str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other(list_href));
    };
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    content::restore_from_trash(&state.pool, id).await?;
    Ok(see_other(list_href))
}

async fn delete_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: CsrfForm,
    post_type: &str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other(list_href));
    };
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    content::delete_permanently(&state.pool, id).await?;
    clear_autosave(&state.pool, id).await;
    crate::activity::record(
        &state.pool,
        &session.user.login,
        "post.delete",
        &format!("Deleted {post_type} #{id}: {}", post.title),
    )
    .await;
    Ok(see_other(list_href))
}

async fn preview_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    post_type: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other("/admin"));
    };
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    crate::routes::public::show_preview(&state, &headers, post).await
}

async fn bulk_kind(
    state: AppState,
    headers: HeaderMap,
    pairs: Vec<(String, String)>,
    post_type: &str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    let mut csrf_token = String::new();
    let mut status = String::new();
    let mut action = String::new();
    let mut ids = Vec::new();
    for (key, value) in pairs {
        match key.as_str() {
            "csrf_token" => csrf_token = value,
            "status" => status = value,
            "action" => action = value,
            "ids" => {
                if let Ok(id) = value.parse::<i64>() {
                    ids.push(id);
                }
            }
            _ => {}
        }
    }
    if !csrf_ok(&csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    ids.sort_unstable();
    ids.dedup();
    let reading = crate::settings::reading(&state.pool).await?;
    let mut affected = 0usize;
    for id in ids {
        let Some(post) = content::find_by_id(&state.pool, id).await? else {
            continue;
        };
        if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
            continue;
        }
        if action == "restore" {
            if post.status == "trash" {
                content::restore_from_trash(&state.pool, id).await?;
                affected += 1;
            }
        } else if action == "delete" {
            if reading.front_page_id == Some(id) {
                let _ = crate::settings::put_raw(&state.pool, "front_page_id", "").await;
            }
            if reading.posts_page_id == Some(id) {
                let _ = crate::settings::put_raw(&state.pool, "posts_page_id", "").await;
            }
            content::delete_permanently(&state.pool, id).await?;
            affected += 1;
        } else if post.status != "trash" {
            content::move_to_trash(&state.pool, id).await?;
            affected += 1;
        }
    }
    if affected > 0 {
        crate::activity::record(
            &state.pool,
            &session.user.login,
            "post.bulk",
            &format!("Bulk {action} on {affected} {post_type}(s)"),
        )
        .await;
    }
    Ok(see_other(&list_back(list_href, &status)))
}

fn list_status(raw: &str) -> &str {
    match raw {
        "draft" | "pending" | "published" | "private" | "scheduled" | "trash" => raw,
        _ => "",
    }
}

fn list_back(list_href: &str, status: &str) -> String {
    let status = list_status(status);
    if status.is_empty() {
        list_href.into()
    } else {
        format!("{list_href}?status={status}")
    }
}

fn password_change(form: &PostForm) -> Option<String> {
    if form.clear_password == "1" {
        Some(String::new())
    } else if form.post_password.trim().is_empty() {
        None
    } else {
        Some(form.post_password.clone())
    }
}

async fn edit_html(state: &AppState, mut template: EditTemplate) -> Result<Response, AppError> {
    if template.editing
        && template.post_id > 0
        && template.seo_title.is_empty()
        && template.seo_description.is_empty()
        && template.seo_og_image.is_empty()
        && !template.seo_noindex
        && let Ok(meta) = crate::seo::load(&state.pool, template.post_id).await
    {
        template.seo_title = meta.title;
        template.seo_description = meta.description;
        template.seo_og_image = meta.og_image;
        template.seo_noindex = meta.noindex;
    }
    if let Some(html) =
        crate::plugins::active_editor(&state.pool, &state.data_dir, &template.body_markdown).await?
    {
        template.plugin_editor = html;
    }
    html(template)
}

async fn quick_edit_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: QuickEditForm,
    post_type: &str,
    list_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(see_other(list_href));
    };
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    let can_publish = crate::users::can_publish(&session.user);
    let status = match form.status.trim() {
        "draft" => "draft",
        "pending" => "pending",
        "published" if can_publish => "published",
        "private" if can_publish => "private",
        _ => post.status.as_str(),
    };
    let categories = content::term_names(&state.pool, id, "category").await?;
    let tags = content::term_names(&state.pool, id, "tag").await?;
    let scheduled_at =
        crate::jobs::schedule_input_value(&content::scheduled_at(&state.pool, id).await?);
    let title = if form.title.trim().is_empty() {
        post.title.as_str()
    } else {
        form.title.trim()
    };
    if content::save(
        &state.pool,
        &state.data_dir,
        content::SaveInput {
            existing_id: Some(id),
            author_id: session.user.id,
            post_type,
            title,
            slug_input: &form.slug,
            body_markdown: &post.body_markdown,
            excerpt_input: &post.excerpt,
            status,
            scheduled_at: &scheduled_at,
            categories: &categories,
            tags: &tags,
            featured_media_id: post.featured_media_id,
            parent_id: post.parent_id,
            menu_order: post.menu_order,
            sticky: post.sticky,
            comments_open: post.comments_open,
            password: None,
        },
    )
    .await
    .is_ok()
    {
        crate::activity::record(
            &state.pool,
            &session.user.login,
            "post.quick_edit",
            &format!("Quick-edited {post_type} #{id}: {title} ({status})"),
        )
        .await;
    }
    Ok(see_other(list_href))
}

async fn autosave_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: AutosaveForm,
    post_type: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if !crate::users::can_write_posts(&session.user) {
        return Ok(forbidden());
    }
    if post_type == "page" && !crate::users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let Some(post) = content::find_by_id(&state.pool, id).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if post.post_type != post_type || !content::can_edit(&session.user, post.author_id) {
        return Ok(forbidden());
    }
    let saved_at = crate::auth::now_rfc3339()?;
    let draft = AutosaveDraft {
        title: form.title,
        body_markdown: form.body_markdown,
        excerpt: form.excerpt,
        saved_at: saved_at.clone(),
    };
    let json = serde_json::to_string(&draft).map_err(|e| AppError::Template(e.to_string()))?;
    crate::settings::put_raw(&state.pool, &autosave_key(id), &json).await?;
    Ok((
        StatusCode::OK,
        axum::Json(serde_json::json!({ "saved_at": saved_at })),
    )
        .into_response())
}

fn autosave_key(id: i64) -> String {
    format!("autosave:{id}")
}

async fn load_autosave(pool: &crate::db::Pool, id: i64) -> Option<AutosaveDraft> {
    let raw = crate::settings::get_raw(pool, &autosave_key(id))
        .await
        .ok()?;
    if raw.is_empty() {
        return None;
    }
    serde_json::from_str::<AutosaveDraft>(&raw).ok()
}

async fn clear_autosave(pool: &crate::db::Pool, id: i64) {
    let _ = sqlx::query("DELETE FROM settings WHERE key = $1")
        .bind(autosave_key(id))
        .execute(pool)
        .await;
}

fn html<T: Template>(template: T) -> Result<Response, AppError> {
    let body = template
        .render()
        .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(body).into_response())
}
