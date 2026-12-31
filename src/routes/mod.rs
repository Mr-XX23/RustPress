pub mod accounts;
pub mod admin;
pub mod api;
pub mod comments;
pub mod database;
pub mod discover;
pub mod import;
pub mod media;
pub mod menus;
pub mod operate;
pub mod passwords;
pub mod plugins;
pub mod posts;
pub mod public;
pub mod redirects;
pub mod reset;
pub mod security;
pub mod settings;
pub mod setup;
pub mod terms;
pub mod themes;
pub mod types;
pub mod visual;
pub mod wp;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

use crate::AppState;
use crate::users;

pub async fn setup_gate(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if path == "/setup"
        || path == "/setup/test-db"
        || path == "/health"
        || path.starts_with("/static/")
    {
        return next.run(request).await;
    }
    match users::user_count(&state.pool).await {
        Ok(0) => Redirect::to("/setup").into_response(),
        Ok(_) => next.run(request).await,
        Err(err) => err.into_response(),
    }
}

pub async fn current_session(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<Option<users::Session>, crate::error::AppError> {
    let Some(id) = crate::auth::cookie_value(headers, crate::auth::COOKIE_NAME) else {
        return Ok(None);
    };
    users::load_session(&state.pool, &id).await
}

pub fn see_other(location: &str) -> Response {
    Redirect::to(location).into_response()
}

pub fn forbidden() -> Response {
    (StatusCode::FORBIDDEN, "forbidden").into_response()
}

pub fn csrf_ok(given: &str, expected: &str) -> bool {
    if given.len() != expected.len() {
        return false;
    }
    given
        .bytes()
        .zip(expected.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert_with(|| {
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' https: data:; media-src 'self' https:; frame-src 'self' https://www.youtube.com https://www.youtube-nocookie.com https://player.vimeo.com https://www.google.com https://maps.google.com",
            )
        });
    response
}
