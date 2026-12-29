use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::menus::{self, MenuTarget, NavItem};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

#[derive(Template)]
#[template(path = "admin_menus.html")]
struct MenusTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    location: String,
    items: Vec<NavItem>,
    top_items: Vec<NavItem>,
    targets: Vec<MenuTarget>,
    error: String,
}

#[derive(Deserialize)]
pub struct MenuQuery {
    #[serde(default)]
    location: String,
}

#[derive(Deserialize)]
pub struct MenuForm {
    csrf_token: String,
    #[serde(default)]
    location: String,
    label: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    post_id: String,
    #[serde(default)]
    parent_id: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
    #[serde(default)]
    location: String,
}

pub async fn get_menus(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MenuQuery>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !menus::can_manage(&session.user) {
        return Ok(forbidden());
    }
    let location = menus::valid_location(&query.location);
    render(
        &state,
        session.user.login,
        session.csrf_token,
        location,
        String::new(),
    )
    .await
}

pub async fn add_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<MenuForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !menus::can_manage(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let location = menus::valid_location(&form.location);
    let post_id = form.post_id.trim().parse::<i64>().ok().filter(|id| *id > 0);
    let parent_id = form
        .parent_id
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0);
    match menus::add_item(
        &state.pool,
        location,
        &form.label,
        &form.url,
        post_id,
        parent_id,
    )
    .await
    {
        Ok(()) => Ok(see_other(&menu_url(location))),
        Err(AppError::Invalid(msg)) => {
            render(
                &state,
                session.user.login,
                session.csrf_token,
                location,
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
    let location = menus::valid_location(&form.location);
    mutate(&state, &headers, &form.csrf_token, location, || async {
        menus::delete_item(&state.pool, location, id).await
    })
    .await
}

pub async fn move_up(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let location = menus::valid_location(&form.location);
    mutate(&state, &headers, &form.csrf_token, location, || async {
        menus::move_item(&state.pool, location, id, -1).await
    })
    .await
}

pub async fn move_down(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let location = menus::valid_location(&form.location);
    mutate(&state, &headers, &form.csrf_token, location, || async {
        menus::move_item(&state.pool, location, id, 1).await
    })
    .await
}

async fn mutate<F, Fut>(
    state: &AppState,
    headers: &HeaderMap,
    csrf_token: &str,
    location: &str,
    action: F,
) -> Result<Response, AppError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), AppError>>,
{
    let Some(session) = current_session(state, headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !menus::can_manage(&session.user) || !csrf_ok(csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    action().await?;
    Ok(see_other(&menu_url(location)))
}

fn menu_url(location: &str) -> String {
    if location == menus::FOOTER {
        "/admin/menus?location=footer".into()
    } else {
        "/admin/menus".into()
    }
}

async fn render(
    state: &AppState,
    login: String,
    csrf_token: String,
    location: &str,
    error: String,
) -> Result<Response, AppError> {
    let items = menus::admin_items(&state.pool, location).await?;
    let top_items = items.clone();
    let html = MenusTemplate {
        login,
        csrf_token,
        nav: "menus",
        location: location.into(),
        items,
        top_items,
        targets: menus::published_targets(&state.pool).await?,
        error,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
