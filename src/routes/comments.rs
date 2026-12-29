use askama::Template;
use axum::extract::{Form, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::comments::{self, Comment};
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};

#[derive(Template)]
#[template(path = "admin_comments.html")]
struct CommentsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    items: Vec<Comment>,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct ReplyForm {
    csrf_token: String,
    body: String,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !comments::can_moderate(&session.user) {
        return Ok(forbidden());
    }
    let items = comments::list_admin(&state.pool).await?;
    let html = CommentsTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "comments",
        items,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn moderate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, action)): Path<(i64, String)>,
    Form(form): Form<CsrfForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !comments::can_moderate(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let status = match action.as_str() {
        "approve" => "approved",
        "spam" => "spam",
        "trash" => "trash",
        _ => return Ok(see_other("/admin/comments")),
    };
    comments::set_status(&state.pool, id, status).await?;
    Ok(see_other("/admin/comments"))
}

pub async fn reply(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<ReplyForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !comments::can_moderate(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(post_id) = comments::find_post_id(&state.pool, id).await? else {
        return Ok(see_other("/admin/comments"));
    };
    let Some(account) = crate::users::find_account(&state.pool, session.user.id).await? else {
        return Ok(see_other("/admin/comments"));
    };
    let author_name = if account.display_name.trim().is_empty() {
        account.login
    } else {
        account.display_name
    };
    let _ = comments::submit_with_status(
        &state.pool,
        post_id,
        Some(id),
        &author_name,
        &account.email,
        &form.body,
        "approved",
    )
    .await;
    Ok(see_other("/admin/comments"))
}
