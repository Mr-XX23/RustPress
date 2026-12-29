use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::{Deserialize, Serialize};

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
    error: String,
}

#[derive(Template)]
#[template(path = "register.html")]
struct RegisterTemplate {
    login: String,
    email: String,
    notice: String,
    error: String,
}

#[derive(Deserialize)]
pub struct RegisterForm {
    login: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct VerifyQuery {
    #[serde(default)]
    token: String,
}

#[derive(Serialize, Deserialize)]
struct PendingRegistration {
    login: String,
    email: String,
    password_hash: String,
    role: String,
    expires_at: String,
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

#[derive(Template)]
#[template(path = "admin_profile.html")]
struct ProfileTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    display_name: String,
    email: String,
    role: String,
    notice: String,
    error: String,
}

#[derive(Deserialize)]
pub struct ProfileForm {
    csrf_token: String,
    display_name: String,
    email: String,
    #[serde(default)]
    current_password: String,
    #[serde(default)]
    new_password: String,
}

#[derive(Deserialize)]
pub struct DeleteUserForm {
    csrf_token: String,
    #[serde(default)]
    reassign_to: String,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let Some(session) = require_admin(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render_users(
        &state,
        session.user.login,
        session.csrf_token,
        String::new(),
    )
    .await
}

async fn render_users(
    state: &AppState,
    login: String,
    csrf_token: String,
    error: String,
) -> Result<Response, AppError> {
    let items = users::list_accounts(&state.pool).await?;
    let html = UsersTemplate {
        login,
        csrf_token,
        nav: "users",
        items,
        error,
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
        Ok(_) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "user.create",
                &format!("Created user {} ({})", form.login.trim(), form.role.trim()),
            )
            .await;
            Ok(see_other("/admin/users"))
        }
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
        Ok(_) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "user.update",
                &format!("Updated user #{id} ({})", form.role.trim()),
            )
            .await;
            Ok(see_other("/admin/users"))
        }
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
    Form(form): Form<DeleteUserForm>,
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
    let reassign_to = form
        .reassign_to
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|target| *target > 0);
    match users::delete_account_reassign(&state.pool, id, session.user.id, reassign_to).await {
        Ok(_) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "user.delete",
                &format!("Deleted user #{id}"),
            )
            .await;
            Ok(see_other("/admin/users"))
        }
        Err(AppError::Invalid(msg)) => {
            render_users(&state, session.user.login, session.csrf_token, msg).await
        }
        Err(err) => Err(err),
    }
}

pub async fn get_register(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if current_session(&state, &headers).await?.is_some() {
        return Ok(see_other("/admin/profile"));
    }
    if !crate::settings::membership(&state.pool)
        .await?
        .registration_enabled
    {
        return crate::routes::public::missing(State(state)).await;
    }
    render_register("", "", "", "")
}

pub async fn post_register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RegisterForm>,
) -> Result<Response, AppError> {
    let membership = crate::settings::membership(&state.pool).await?;
    if !membership.registration_enabled {
        return crate::routes::public::missing(State(state)).await;
    }
    let key = crate::routes::operate::client_key(&headers);
    if !state.limits.allow(
        "register",
        &key,
        crate::limits::LOGIN_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let login = form.login.trim();
    let email = form.email.trim();
    if let Err(msg) = users::validate_setup(login, email, &form.password) {
        return render_register(login, email, "", msg);
    }
    let mail_settings = crate::settings::mail(&state.pool).await?;
    if mail_settings.enabled() {
        if users::find_account_by_login(&state.pool, login)
            .await?
            .is_some()
            || users::find_id_by_email(&state.pool, email).await?.is_some()
        {
            return render_register(login, email, "", "Login or email is already used.");
        }
        let password_hash = crate::auth::hash_password(&form.password)?;
        let token = crate::auth::random_token()?;
        let key = format!("pending_reg:{}", crate::auth::hash_token(&token));
        let payload = PendingRegistration {
            login: login.to_string(),
            email: email.to_string(),
            password_hash,
            role: membership.default_role,
            expires_at: crate::auth::reset_expires_at_rfc3339()?,
        };
        let encoded =
            serde_json::to_string(&payload).map_err(|e| AppError::Template(e.to_string()))?;
        crate::settings::put_raw(&state.pool, &key, &encoded).await?;
        let verify_url = format!("{}/register/verify?token={token}", state.public_url);
        if let Err(err) = crate::mail::send_verification(&mail_settings, email, &verify_url).await {
            let _ = sqlx::query("DELETE FROM settings WHERE key = $1")
                .bind(&key)
                .execute(&state.pool)
                .await;
            return Err(err);
        }
        return render_register(
            "",
            "",
            "Check your email to verify your address and finish creating your account.",
            "",
        );
    }
    match users::create_account(
        &state.pool,
        login,
        email,
        &form.password,
        &membership.default_role,
    )
    .await
    {
        Ok(user_id) => sign_in_new_user(&state, user_id).await,
        Err(AppError::Invalid(msg)) => render_register(login, email, "", &msg),
        Err(err) => Err(err),
    }
}

pub async fn verify_register(
    State(state): State<AppState>,
    Query(query): Query<VerifyQuery>,
) -> Result<Response, AppError> {
    let token = query.token.trim();
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return render_register(
            "",
            "",
            "",
            "This verification link is invalid or has expired.",
        );
    }
    let key = format!("pending_reg:{}", crate::auth::hash_token(token));
    let raw = crate::settings::get_raw(&state.pool, &key).await?;
    if raw.is_empty() {
        return render_register(
            "",
            "",
            "",
            "This verification link is invalid or has expired.",
        );
    }
    sqlx::query("DELETE FROM settings WHERE key = $1")
        .bind(&key)
        .execute(&state.pool)
        .await?;
    let Ok(pending) = serde_json::from_str::<PendingRegistration>(&raw) else {
        return render_register(
            "",
            "",
            "",
            "This verification link is invalid or has expired.",
        );
    };
    if crate::auth::is_expired(&pending.expires_at) {
        return render_register(
            "",
            "",
            "",
            "This verification link is invalid or has expired.",
        );
    }
    match users::create_account_with_hash(
        &state.pool,
        &pending.login,
        &pending.email,
        &pending.password_hash,
        &pending.role,
    )
    .await
    {
        Ok(user_id) => sign_in_new_user(&state, user_id).await,
        Err(AppError::Invalid(msg)) => render_register(&pending.login, &pending.email, "", &msg),
        Err(err) => Err(err),
    }
}

async fn sign_in_new_user(state: &AppState, user_id: i64) -> Result<Response, AppError> {
    let session = users::create_session(&state.pool, user_id).await?;
    let mut response = see_other("/admin/profile");
    response.headers_mut().insert(
        axum::http::header::SET_COOKIE,
        crate::auth::session_cookie(&session.id, state.cookie_secure)
            .parse()
            .map_err(|e| AppError::Auth(format!("cookie: {e}")))?,
    );
    Ok(response)
}

fn render_register(
    login: &str,
    email: &str,
    notice: &str,
    error: &str,
) -> Result<Response, AppError> {
    let html = RegisterTemplate {
        login: login.into(),
        email: email.into(),
        notice: notice.into(),
        error: error.into(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    let Some(account) = users::find_account(&state.pool, session.user.id).await? else {
        return Ok(see_other("/admin/login"));
    };
    render_profile(
        session.user.login,
        session.csrf_token,
        account.display_name,
        account.email,
        account.role,
        String::new(),
        String::new(),
    )
}

pub async fn post_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ProfileForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match users::update_profile(
        &state.pool,
        session.user.id,
        &form.display_name,
        &form.email,
        &form.current_password,
        &form.new_password,
    )
    .await
    {
        Ok(()) => render_profile(
            session.user.login,
            session.csrf_token,
            form.display_name,
            form.email,
            session.user.role,
            "Profile updated.".into(),
            String::new(),
        ),
        Err(AppError::Invalid(msg)) => render_profile(
            session.user.login,
            session.csrf_token,
            form.display_name,
            form.email,
            session.user.role,
            String::new(),
            msg,
        ),
        Err(err) => Err(err),
    }
}

fn render_profile(
    login: String,
    csrf_token: String,
    display_name: String,
    email: String,
    role: String,
    notice: String,
    error: String,
) -> Result<Response, AppError> {
    let html = ProfileTemplate {
        login,
        csrf_token,
        nav: "profile",
        display_name,
        email,
        role,
        notice,
        error,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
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
