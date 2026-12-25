use askama::Template;
use axum::extract::{Form, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users::{self, Account};

#[derive(Template)]
#[template(path = "admin_users.html")]
struct UsersTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    items: Vec<Account>,
}

#[derive(Template)]
#[template(path = "admin_user_edit.html")]
struct UserEditTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    heading: String,
    action: String,
    user_login: String,
    email: String,
    role: String,
    error: String,
    creating: bool,
}

#[derive(Deserialize)]
pub struct UserForm {
    csrf_token: String,
    #[serde(default)]
    login: String,
    email: String,
    #[serde(default)]
    password: String,
    role: String,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let items = users::list_accounts(&state.pool).await?;
    let html = UsersTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "users",
        items,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn new_user(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render_edit(
        session.user.login,
        session.csrf_token,
        "New user",
        "/admin/users",
        "",
        "",
        "author",
        "",
        true,
    )
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<UserForm>,
) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match users::create_account(
        &state.pool,
        &form.login,
        &form.email,
        &form.password,
        &form.role,
    )
    .await
    {
        Ok(_) => Ok(see_other("/admin/users")),
        Err(AppError::Invalid(msg)) => render_edit(
            session.user.login,
            session.csrf_token,
            "New user",
            "/admin/users",
            &form.login,
            &form.email,
            &form.role,
            &msg,
            true,
        ),
        Err(err) => Err(err),
    }
}

pub async fn edit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let Some(account) = users::find_account(&state.pool, id).await? else {
        return Ok(see_other("/admin/users"));
    };
    render_edit(
        session.user.login,
        session.csrf_token,
        &format!("Edit {}", account.login),
        &format!("/admin/users/{id}"),
        &account.login,
        &account.email,
        &account.role,
        "",
        false,
    )
}

pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<UserForm>,
) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match users::update_account(&state.pool, id, &form.email, &form.role, &form.password).await {
        Ok(_) => Ok(see_other("/admin/users")),
        Err(AppError::Invalid(msg)) => render_edit(
            session.user.login,
            session.csrf_token,
            "Edit user",
            &format!("/admin/users/{id}"),
            &form.login,
            &form.email,
            &form.role,
            &msg,
            false,
        ),
        Err(err) => Err(err),
    }
}

pub async fn delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match users::delete_account(&state.pool, id, session.user.id).await {
        Ok(_) => Ok(see_other("/admin/users")),
        Err(AppError::Invalid(_)) => Ok(see_other("/admin/users")),
        Err(err) => Err(err),
    }
}

async fn require_admin(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<users::Session>, AppError> {
    current_session(state, headers).await
}

#[allow(clippy::too_many_arguments)]
fn render_edit(
    login: String,
    csrf_token: String,
    heading: &str,
    action: &str,
    user_login: &str,
    email: &str,
    role: &str,
    error: &str,
    creating: bool,
) -> Result<Response, AppError> {
    let html = UserEditTemplate {
        login,
        csrf_token,
        nav: "users",
        heading: heading.into(),
        action: action.into(),
        user_login: user_login.into(),
        email: email.into(),
        role: role.into(),
        error: error.into(),
        creating,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
