use askama::Template;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::auth;
use crate::content;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::totp;
use crate::users;

#[derive(Template)]
#[template(path = "login.html")]
struct LoginTemplate {
    error: String,
}

#[derive(Template)]
#[template(path = "login_totp.html")]
struct TotpLoginTemplate {
    error: String,
}

#[derive(Template)]
#[template(path = "admin.html")]
struct AdminTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    post_count: i64,
    page_count: i64,
    published_count: i64,
    draft_count: i64,
}

#[derive(Deserialize)]
pub struct LoginForm {
    login: String,
    password: String,
}

#[derive(Deserialize)]
pub struct LogoutForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct TotpForm {
    code: String,
}

pub async fn get_login(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if current_session(&state, &headers).await?.is_some() {
        return Ok(see_other("/admin"));
    }
    render_login("")
}

pub async fn post_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let key = crate::routes::operate::client_key(&headers);
    if !state.limits.allow(
        "login",
        &key,
        crate::limits::LOGIN_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let found = users::find_by_login(&state.pool, form.login.trim()).await?;
    let Some((user, password_hash)) = found else {
        auth::delay_failed_login().await;
        return render_login("Invalid login or password.");
    };
    if !auth::verify_password(&form.password, &password_hash) {
        auth::delay_failed_login().await;
        return render_login("Invalid login or password.");
    }
    if users::totp_enabled(&state.pool, user.id).await? {
        let challenge = users::create_login_challenge(&state.pool, user.id).await?;
        let mut response = see_other("/admin/login/totp");
        response.headers_mut().insert(
            header::SET_COOKIE,
            auth::totp_challenge_cookie(&challenge, state.cookie_secure)
                .parse()
                .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
        );
        return Ok(response);
    }
    finish_login(&state, user.id).await
}

pub async fn get_totp_login(headers: HeaderMap) -> Result<Response, AppError> {
    if auth::cookie_value(&headers, auth::TOTP_CHALLENGE_COOKIE).is_none() {
        return Ok(see_other("/admin/login"));
    }
    render_totp("")
}

pub async fn post_totp_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<TotpForm>,
) -> Result<Response, AppError> {
    let key = crate::routes::operate::client_key(&headers);
    if !state.limits.allow(
        "login",
        &key,
        crate::limits::LOGIN_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let Some(challenge_id) = auth::cookie_value(&headers, auth::TOTP_CHALLENGE_COOKIE) else {
        return Ok(see_other("/admin/login"));
    };
    let user_id = users::consume_login_challenge(&state.pool, &challenge_id).await;
    let user_id = match user_id {
        Ok(id) => id,
        Err(_) => {
            auth::delay_failed_login().await;
            return render_totp("Sign in again and enter a fresh code.");
        }
    };
    let Some(secret) = users::totp_secret(&state.pool, user_id).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !totp::verify_code(&secret, form.code.trim()).unwrap_or(false) {
        auth::delay_failed_login().await;
        let challenge = users::create_login_challenge(&state.pool, user_id).await?;
        let mut response = render_totp("That code did not match.")?;
        response.headers_mut().insert(
            header::SET_COOKIE,
            auth::totp_challenge_cookie(&challenge, state.cookie_secure)
                .parse()
                .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
        );
        return Ok(response);
    }
    let mut response = finish_login(&state, user_id).await?;
    response.headers_mut().append(
        header::SET_COOKIE,
        auth::clear_totp_challenge_cookie(state.cookie_secure)
            .parse()
            .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
    );
    Ok(response)
}

async fn finish_login(state: &AppState, user_id: i64) -> Result<Response, AppError> {
    crate::hooks::fire(crate::hooks::Event::Login);
    let session = users::create_session(&state.pool, user_id).await?;
    let mut response = see_other("/admin");
    response.headers_mut().insert(
        header::SET_COOKIE,
        auth::session_cookie(&session.id, state.cookie_secure)
            .parse()
            .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
    );
    Ok(response)
}

pub async fn dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    let counts = content::dashboard_counts(&state.pool).await?;
    let html = AdminTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "dashboard",
        post_count: counts.posts,
        page_count: counts.pages,
        published_count: counts.published,
        draft_count: counts.drafts,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn post_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    users::delete_session(&state.pool, &session.id).await?;
    let mut response = see_other("/admin/login");
    response.headers_mut().insert(
        header::SET_COOKIE,
        auth::clear_session_cookie(state.cookie_secure)
            .parse()
            .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
    );
    Ok(response)
}

fn render_login(error: &str) -> Result<Response, AppError> {
    let html = LoginTemplate {
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn render_totp(error: &str) -> Result<Response, AppError> {
    let html = TotpLoginTemplate {
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
