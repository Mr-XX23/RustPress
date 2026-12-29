use std::path::Path;

use askama::Template;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::activity;
use crate::error::AppError;
use crate::operate;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_update.html")]
struct UpdateTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    version: String,
    latest: String,
    staged: bool,
    error: String,
    notice: String,
}

#[derive(Template)]
#[template(path = "admin_health.html")]
struct HealthTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    version: String,
    db_engine: &'static str,
    schema_phase: String,
    db_size: String,
    upload_files: usize,
    upload_size: String,
    post_count: i64,
    page_count: i64,
    user_count: i64,
    pending_comments: i64,
    pending_jobs: i64,
    active_theme: String,
    enabled_plugins: usize,
    smtp_enabled: bool,
    smtp_summary: String,
    default_email: String,
    notice: String,
    error: String,
}

#[derive(Template)]
#[template(path = "admin_activity.html")]
struct ActivityTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    q: String,
    entries: Vec<activity::Entry>,
}

#[derive(Deserialize)]
pub struct ConfirmForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct TestMailForm {
    csrf_token: String,
    to: String,
}

#[derive(Deserialize)]
pub struct ActivityQuery {
    #[serde(default)]
    q: String,
}

pub async fn health(State(state): State<AppState>) -> Result<Response, AppError> {
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    Ok((StatusCode::OK, "ok").into_response())
}

pub async fn admin_health(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render_health(&state, &session, "", "").await
}

pub async fn test_mail(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Form(form): axum::Form<TestMailForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let mail_settings = crate::settings::mail(&state.pool).await?;
    match crate::mail::send_test(&mail_settings, form.to.trim()).await {
        Ok(()) => {
            activity::record(
                &state.pool,
                &session.user.login,
                "mail.test",
                form.to.trim(),
            )
            .await;
            render_health(
                &state,
                &session,
                &format!("Test email sent to {}.", form.to.trim()),
                "",
            )
            .await
        }
        Err(AppError::Invalid(msg)) | Err(AppError::Config(msg)) => {
            render_health(&state, &session, "", &msg).await
        }
        Err(err) => Err(err),
    }
}

pub async fn activity_log(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ActivityQuery>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let q = query.q.trim().to_string();
    let mut entries = activity::list(&state.pool).await?;
    if !q.is_empty() {
        let needle = q.to_ascii_lowercase();
        entries.retain(|e| {
            e.actor.to_ascii_lowercase().contains(&needle)
                || e.action.to_ascii_lowercase().contains(&needle)
                || e.details.to_ascii_lowercase().contains(&needle)
        });
    }
    let html = ActivityTemplate {
        login: session.user.login,
        csrf_token: session.csrf_token,
        nav: "activity",
        q,
        entries,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

async fn render_health(
    state: &AppState,
    session: &users::Session,
    notice: &str,
    error: &str,
) -> Result<Response, AppError> {
    let counts = crate::content::dashboard_counts(&state.pool).await?;
    let user_count = users::user_count(&state.pool).await?;
    let pending_comments = crate::comments::pending_count(&state.pool).await?;
    let pending_jobs: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE status = 'pending'")
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);
    let schema_phase = crate::db::schema_phase(&state.pool).await?;
    let db_engine = if crate::db::is_postgres() {
        "PostgreSQL"
    } else {
        "SQLite"
    };
    let db_size = if crate::db::is_postgres() {
        "remote/managed".into()
    } else {
        let bytes = std::fs::metadata(state.data_dir.join("rustpress.db"))
            .map(|m| m.len())
            .unwrap_or(0);
        format_bytes(bytes)
    };
    let (upload_files, upload_bytes) = dir_stats(&state.data_dir.join("uploads"));
    let active_theme = crate::themes::active(&state.pool).await?;
    let enabled_plugins = crate::plugins::list(&state.pool)
        .await?
        .into_iter()
        .filter(|p| p.enabled)
        .count();
    let mail = crate::settings::mail(&state.pool).await?;
    let smtp_summary = format!("{}:{} ({})", mail.host, mail.port, mail.from);
    let default_email = users::find_account(&state.pool, session.user.id)
        .await?
        .map(|a| a.email)
        .unwrap_or_default();
    let html = HealthTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "health",
        version: operate::VERSION.to_string(),
        db_engine,
        schema_phase,
        db_size,
        upload_files,
        upload_size: format_bytes(upload_bytes),
        post_count: counts.posts,
        page_count: counts.pages,
        user_count,
        pending_comments,
        pending_jobs,
        active_theme,
        enabled_plugins,
        smtp_enabled: mail.enabled(),
        smtp_summary,
        default_email,
        notice: notice.to_string(),
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn dir_stats(root: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;
    if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

pub async fn update_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    render_update(&state, &session, "", "").await
}

pub async fn download_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Form(form): axum::Form<ConfirmForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if state.update_url.trim().is_empty() {
        return render_update(
            &state,
            &session,
            "Set RUSTPRESS_UPDATE_URL to check for a release.",
            "",
        )
        .await;
    }
    let dest = operate::staged_binary(&state.data_dir);
    match operate::download_update(&state.update_url, &dest) {
        Ok(()) => {
            render_update(
                &state,
                &session,
                "",
                "Update downloaded. Stop the service, replace the binary with the staged file, then start it.",
            )
            .await
        }
        Err(AppError::Invalid(msg)) => render_update(&state, &session, &msg, "").await,
        Err(err) => Err(err),
    }
}

async fn render_update(
    state: &AppState,
    session: &users::Session,
    error: &str,
    notice: &str,
) -> Result<Response, AppError> {
    let latest = if state.update_url.trim().is_empty() {
        String::new()
    } else {
        operate::check_update(&state.update_url).unwrap_or_default()
    };
    let staged = operate::staged_binary(&state.data_dir).is_file();
    let html = UpdateTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "update",
        version: operate::VERSION.to_string(),
        latest,
        staged,
        error: error.to_string(),
        notice: notice.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

pub fn client_key(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        let first = forwarded.split(',').next().unwrap_or("").trim();
        if !first.is_empty() {
            return first.to_string();
        }
    }
    "local".into()
}

pub fn too_many() -> Response {
    (StatusCode::TOO_MANY_REQUESTS, "too many requests").into_response()
}
