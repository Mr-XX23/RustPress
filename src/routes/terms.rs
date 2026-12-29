use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::content::{self, ListedTerm};
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_terms.html")]
struct TermsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    singular: String,
    base_href: String,
    public_prefix: String,
    items: Vec<ListedTerm>,
    edit_id: i64,
    form_name: String,
    form_slug: String,
    error: String,
    notice: String,
}

#[derive(Deserialize)]
pub struct TermsQuery {
    #[serde(default)]
    edit: Option<i64>,
    #[serde(default)]
    saved: String,
}

#[derive(Deserialize)]
pub struct TermForm {
    csrf_token: String,
    name: String,
    #[serde(default)]
    slug: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn list_categories(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TermsQuery>,
) -> Result<Response, AppError> {
    list_kind(
        state,
        headers,
        query,
        "category",
        "categories",
        "Categories",
        "category",
        "/admin/categories",
        "/category",
    )
    .await
}

pub async fn list_tags(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TermsQuery>,
) -> Result<Response, AppError> {
    list_kind(
        state,
        headers,
        query,
        "tag",
        "tags",
        "Tags",
        "tag",
        "/admin/tags",
        "/tag",
    )
    .await
}

pub async fn create_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<TermForm>,
) -> Result<Response, AppError> {
    create_kind(
        state,
        headers,
        form,
        "category",
        "categories",
        "Categories",
        "category",
        "/admin/categories",
        "/category",
    )
    .await
}

pub async fn create_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<TermForm>,
) -> Result<Response, AppError> {
    create_kind(
        state,
        headers,
        form,
        "tag",
        "tags",
        "Tags",
        "tag",
        "/admin/tags",
        "/tag",
    )
    .await
}

pub async fn update_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<TermForm>,
) -> Result<Response, AppError> {
    update_kind(
        state,
        headers,
        id,
        form,
        "category",
        "categories",
        "Categories",
        "category",
        "/admin/categories",
        "/category",
    )
    .await
}

pub async fn update_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<TermForm>,
) -> Result<Response, AppError> {
    update_kind(
        state,
        headers,
        id,
        form,
        "tag",
        "tags",
        "Tags",
        "tag",
        "/admin/tags",
        "/tag",
    )
    .await
}

pub async fn delete_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    delete_kind(state, headers, id, form, "category", "/admin/categories").await
}

pub async fn delete_tag(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    delete_kind(state, headers, id, form, "tag", "/admin/tags").await
}

#[allow(clippy::too_many_arguments)]
async fn list_kind(
    state: AppState,
    headers: HeaderMap,
    query: TermsQuery,
    taxonomy: &str,
    nav: &'static str,
    heading: &str,
    singular: &str,
    base_href: &str,
    public_prefix: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    let mut edit_id = 0;
    let mut form_name = String::new();
    let mut form_slug = String::new();
    if let Some(id) = query.edit
        && let Some(term) = content::find_term_by_id(&state.pool, id, taxonomy).await?
    {
        edit_id = term.id;
        form_name = term.name;
        form_slug = term.slug;
    }
    let notice = if query.saved == "1" {
        format!("{} saved.", capitalize(singular))
    } else if query.saved == "deleted" {
        format!("{} deleted.", capitalize(singular))
    } else {
        String::new()
    };
    render(
        &state,
        TermsTemplate {
            login: session.user.login,
            csrf_token: session.csrf_token,
            nav,
            heading: heading.into(),
            singular: singular.into(),
            base_href: base_href.into(),
            public_prefix: public_prefix.into(),
            items: content::list_terms(&state.pool, taxonomy).await?,
            edit_id,
            form_name,
            form_slug,
            error: String::new(),
            notice,
        },
    )
}

#[allow(clippy::too_many_arguments)]
async fn create_kind(
    state: AppState,
    headers: HeaderMap,
    form: TermForm,
    taxonomy: &str,
    nav: &'static str,
    heading: &str,
    singular: &str,
    base_href: &str,
    public_prefix: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match content::create_term(&state.pool, taxonomy, &form.name, &form.slug).await {
        Ok(_) => Ok(see_other(&format!("{base_href}?saved=1"))),
        Err(AppError::Invalid(msg)) => render(
            &state,
            TermsTemplate {
                login: session.user.login,
                csrf_token: session.csrf_token,
                nav,
                heading: heading.into(),
                singular: singular.into(),
                base_href: base_href.into(),
                public_prefix: public_prefix.into(),
                items: content::list_terms(&state.pool, taxonomy).await?,
                edit_id: 0,
                form_name: form.name,
                form_slug: form.slug,
                error: msg,
                notice: String::new(),
            },
        ),
        Err(err) => Err(err),
    }
}

#[allow(clippy::too_many_arguments)]
async fn update_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: TermForm,
    taxonomy: &str,
    nav: &'static str,
    heading: &str,
    singular: &str,
    base_href: &str,
    public_prefix: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match content::update_term(&state.pool, id, taxonomy, &form.name, &form.slug).await {
        Ok(()) => Ok(see_other(&format!("{base_href}?saved=1"))),
        Err(AppError::Invalid(msg)) => render(
            &state,
            TermsTemplate {
                login: session.user.login,
                csrf_token: session.csrf_token,
                nav,
                heading: heading.into(),
                singular: singular.into(),
                base_href: base_href.into(),
                public_prefix: public_prefix.into(),
                items: content::list_terms(&state.pool, taxonomy).await?,
                edit_id: id,
                form_name: form.name,
                form_slug: form.slug,
                error: msg,
                notice: String::new(),
            },
        ),
        Err(err) => Err(err),
    }
}

async fn delete_kind(
    state: AppState,
    headers: HeaderMap,
    id: i64,
    form: CsrfForm,
    taxonomy: &str,
    base_href: &str,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::can_manage_pages(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    content::delete_term(&state.pool, id, taxonomy).await?;
    Ok(see_other(&format!("{base_href}?saved=deleted")))
}

fn render(_state: &AppState, template: TermsTemplate) -> Result<Response, AppError> {
    let html = template
        .render()
        .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}
