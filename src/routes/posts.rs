use askama::Template;
use axum::extract::{Form, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::content::{self, Post, Revision};
use crate::error::AppError;
use crate::media::{self, Media};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

#[derive(Template)]
#[template(path = "admin_list.html")]
struct ListTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    new_href: String,
    items: Vec<Post>,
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
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn list_posts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    list_kind(state, headers, "post", "posts", "Posts", "/admin/posts/new").await
}

pub async fn list_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    list_kind(state, headers, "page", "pages", "Pages", "/admin/pages/new").await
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
    post_type: &str,
    nav: &'static str,
    heading: &str,
    new_href: &str,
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
    let author_id = if matches!(session.user.role.as_str(), "author" | "contributor") {
        Some(session.user.id)
    } else {
        None
    };
    let items = content::list_admin(&state.pool, post_type, author_id).await?;
    html(ListTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav,
        heading: heading.into(),
        new_href: new_href.into(),
        items,
    })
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
    html(EditTemplate {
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
    })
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
        },
    )
    .await
    {
        Ok(_) => Ok(see_other(list_href)),
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            html(EditTemplate {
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
            })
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
    html(EditTemplate {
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
    })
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
        },
    )
    .await
    {
        Ok(_) => Ok(see_other(list_href)),
        Err(AppError::Invalid(msg)) => {
            let can_publish = crate::users::can_publish(&session.user);
            html(EditTemplate {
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
            })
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

fn html<T: Template>(template: T) -> Result<Response, AppError> {
    let body = template
        .render()
        .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(body).into_response())
}
