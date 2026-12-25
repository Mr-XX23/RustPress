use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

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
    filtered: bool,
    show_tree: bool,
    items: Vec<ListRow>,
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
    status: String,
    scheduled_at: String,
    error: String,
    show_terms: bool,
    categories: String,
    tags: String,
    media: Vec<Media>,
    revisions: Vec<Revision>,
    editing: bool,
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
}

#[derive(Deserialize)]
pub struct PostForm {
    csrf_token: String,
    title: String,
    slug: String,
    body_markdown: String,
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
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    status: String,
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
    let mut posts = content::list_admin(&state.pool, post_type, author_id).await?;
    if !status.is_empty() {
        posts.retain(|post| post.status == status);
    }
    let style = crate::settings::permalink_style(&state.pool).await?;
    let mut items = Vec::new();
    for post in posts {
        items.push(ListRow {
            parent_title: content::parent_title(&state.pool, post.parent_id).await?,
            href: content::permalink(&style, &post),
            id: post.id,
            post_type: post.post_type,
            status: post.status,
            title: post.title,
            slug: post.slug,
            menu_order: post.menu_order,
        });
    }
    html(ListTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav,
        heading: heading.into(),
        new_href,
        list_href,
        bulk_href,
        filtered: !status.is_empty(),
        status,
        show_tree: post_type == "page",
        items,
    })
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
            status: "draft".into(),
            scheduled_at: String::new(),
            error: String::new(),
            show_terms: nav == "posts",
            categories: String::new(),
            tags: String::new(),
            media: media::list(&state.pool).await?,
            revisions: Vec::new(),
            editing: false,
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
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: Vec::new(),
                    editing: false,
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
        Ok(_) => Ok(see_other(list_href)),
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
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: Vec::new(),
                    editing: false,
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
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: content::list_revisions(&state.pool, id).await?,
                    editing: true,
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
        Ok(_) => Ok(see_other(list_href)),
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
                    status: form.status,
                    scheduled_at: form.scheduled_at,
                    error: msg,
                    show_terms: nav == "posts",
                    categories: form.categories,
                    tags: form.tags,
                    media: media::list(&state.pool).await?,
                    revisions: content::list_revisions(&state.pool, id).await?,
                    editing: true,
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
    content::set_status(&state.pool, id, "trash").await?;
    Ok(see_other(list_href))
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
    let mut ids = Vec::new();
    for (key, value) in pairs {
        match key.as_str() {
            "csrf_token" => csrf_token = value,
            "status" => status = value,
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
    for id in ids {
        let Some(post) = content::find_by_id(&state.pool, id).await? else {
            continue;
        };
        if post.post_type != post_type
            || post.status == "trash"
            || !content::can_edit(&session.user, post.author_id)
        {
            continue;
        }
        content::set_status(&state.pool, id, "trash").await?;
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
    if let Some(html) =
        crate::plugins::active_editor(&state.pool, &state.data_dir, &template.body_markdown).await?
    {
        template.plugin_editor = html;
    }
    html(template)
}

fn html<T: Template>(template: T) -> Result<Response, AppError> {
    let body = template
        .render()
        .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(body).into_response())
}
