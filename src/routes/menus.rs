use askama::Template;
use axum::extract::{Form, Path, State};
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
    items: Vec<NavItem>,
    targets: Vec<MenuTarget>,
    error: String,
}

#[derive(Deserialize)]
pub struct MenuForm {
    csrf_token: String,
    label: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    post_id: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn get_menus(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !menus::can_manage(&session.user) {
        return Ok(forbidden());
    }
    render(
        &state,
        session.user.login,
        session.csrf_token,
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
    let post_id = form.post_id.trim().parse::<i64>().ok().filter(|id| *id > 0);
    match menus::add_item(&state.pool, &form.label, &form.url, post_id).await {
        Ok(()) => Ok(see_other("/admin/menus")),
        Err(AppError::Invalid(msg)) => {
            render(&state, session.user.login, session.csrf_token, msg).await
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
    mutate(&state, &headers, &form.csrf_token, || async {
        menus::delete_item(&state.pool, id).await
    })
    .await
}

pub async fn move_up(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    mutate(&state, &headers, &form.csrf_token, || async {
        menus::move_item(&state.pool, id, -1).await
    })
    .await
}

pub async fn move_down(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    mutate(&state, &headers, &form.csrf_token, || async {
        menus::move_item(&state.pool, id, 1).await
    })
    .await
}

async fn mutate<F, Fut>(
    state: &AppState,
    headers: &HeaderMap,
    csrf_token: &str,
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
    Ok(see_other("/admin/menus"))
}

async fn render(
    state: &AppState,
    login: String,
    csrf_token: String,
    error: String,
) -> Result<Response, AppError> {
    let html = MenusTemplate {
        login,
        csrf_token,
        nav: "menus",
        items: menus::admin_items(&state.pool).await?,
        targets: menus::published_targets(&state.pool).await?,
        error,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
