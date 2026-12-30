use askama::Template;
use axum::extract::{Form, Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::redirects::{self, RedirectRule};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_redirects.html")]
struct RedirectsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    rules: Vec<RedirectRule>,
    error: String,
}

#[derive(Deserialize)]
pub struct CreateRedirectForm {
    csrf_token: String,
    source_path: String,
    target_url: String,
    #[serde(default)]
    status_code: i64,
}

#[derive(Deserialize)]
pub struct CsrfForm {
    csrf_token: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render(&state, &session, "").await
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CreateRedirectForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match redirects::create(
        &state.pool,
        &form.source_path,
        &form.target_url,
        form.status_code,
    )
    .await
    {
        Ok(()) => Ok(see_other("/admin/redirects")),
        Err(AppError::Invalid(msg)) => render(&state, &session, &msg).await,
        Err(err) => Err(err),
    }
}

pub async fn delete(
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
    redirects::delete(&state.pool, id).await?;
    Ok(see_other("/admin/redirects"))
}

pub async fn redirect_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method();
    let path = request.uri().path();
    let skip = (method != Method::GET && method != Method::HEAD)
        || path == "/"
        || path.starts_with("/admin")
        || path.starts_with("/static/")
        || path.starts_with("/uploads/")
        || path.starts_with("/visual/")
        || path.starts_with("/api/")
        || path.starts_with("/wp-json")
        || path == "/health"
        || path == "/setup";
    if !skip
        && let Ok(Some((target, code))) = redirects::resolve_and_hit(&state.pool, path).await
        && let Ok(location) = HeaderValue::from_str(&target)
    {
        let status = if code == 302 {
            StatusCode::FOUND
        } else {
            StatusCode::MOVED_PERMANENTLY
        };
        let mut resp = status.into_response();
        resp.headers_mut().insert(header::LOCATION, location);
        return resp;
    }
    next.run(request).await
}

async fn render(
    state: &AppState,
    session: &users::Session,
    error: &str,
) -> Result<Response, AppError> {
    let html = RedirectsTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "redirects",
        rules: redirects::list(&state.pool).await?,
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
