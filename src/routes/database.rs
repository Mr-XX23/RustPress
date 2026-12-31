use std::path::PathBuf;
use std::time::Duration;

use askama::Template;
use axum::extract::{Form, Query, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::activity;
use crate::db_migrate;
use crate::error::AppError;
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_database.html")]
struct DatabaseTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    is_postgres: bool,
    active_engine: &'static str,
    schema_phase: String,
    total_rows: usize,
    db_location: String,
    env_override: bool,
    saved_engine: String,
    needs_restart: bool,
    has_revert_target: bool,
    revert_target_label: String,
    revert_target_engine: String,
    revert_saved_at: String,
    default_sqlite_path: String,
    target_input: String,
    notice: String,
    error: String,
}

#[derive(Template)]
#[template(path = "admin_restarting.html")]
struct RestartingTemplate {
    heading: String,
    detail: String,
    redirect_to: String,
}

#[derive(Deserialize, Default)]
pub struct DatabaseQuery {
    #[serde(default)]
    restarted: Option<String>,
}

#[derive(Deserialize)]
pub struct TestTargetForm {
    csrf_token: String,
    target_engine: String,
    #[serde(default)]
    postgres_url: String,
    #[serde(default)]
    sqlite_path: String,
}

#[derive(Deserialize)]
pub struct MigrateDbForm {
    csrf_token: String,
    target_engine: String,
    #[serde(default)]
    postgres_url: String,
    #[serde(default)]
    sqlite_path: String,
}

#[derive(Deserialize)]
pub struct RestartDbForm {
    csrf_token: String,
}

#[derive(Deserialize)]
pub struct RevertDbForm {
    csrf_token: String,
    #[serde(default)]
    restart_now: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DatabaseQuery>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    let notice = if query.restarted.as_deref() == Some("1") {
        let engine = if crate::db::is_postgres() {
            "PostgreSQL"
        } else {
            "SQLite"
        };
        let phase = crate::db::schema_phase(&state.pool).await?;
        format!(
            "RustPress restarted cleanly and is now running on {engine} (schema phase {phase})."
        )
    } else {
        String::new()
    };
    render(&state, &session, "", &notice, "").await
}

pub async fn test_target(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<TestTargetForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    if form.target_engine == "postgres" {
        match db_migrate::connect_postgres(&form.postgres_url).await {
            Ok(pool) => {
                pool.close().await;
                render(
                    &state,
                    &session,
                    &form.postgres_url,
                    "Connected to target PostgreSQL server successfully. Ready to migrate.",
                    "",
                )
                .await
            }
            Err(AppError::Invalid(msg)) => {
                render(&state, &session, &form.postgres_url, "", &msg).await
            }
            Err(err) => Err(err),
        }
    } else {
        let path = resolve_sqlite_path(&state, &form.sqlite_path);
        match db_migrate::connect_sqlite_file(&path).await {
            Ok(pool) => {
                pool.close().await;
                render(
                    &state,
                    &session,
                    &path.to_string_lossy(),
                    &format!(
                        "SQLite target path ({}) is writable and ready.",
                        path.display()
                    ),
                    "",
                )
                .await
            }
            Err(AppError::Invalid(msg)) => {
                render(&state, &session, &form.sqlite_path, "", &msg).await
            }
            Err(err) => Err(err),
        }
    }
}

pub async fn migrate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<MigrateDbForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let result = if form.target_engine == "postgres" {
        db_migrate::migrate_to_postgres(&state.pool, &state.data_dir, &form.postgres_url).await
    } else {
        let path = resolve_sqlite_path(&state, &form.sqlite_path);
        db_migrate::migrate_to_sqlite(&state.pool, &state.data_dir, &path).await
    };
    match result {
        Ok(report) => {
            activity::record(
                &state.pool,
                &session.user.login,
                "database.migrate",
                &format!(
                    "Migrated {} tables ({} rows) to {}",
                    report.tables_copied, report.rows_copied, report.target_engine
                ),
            )
            .await;
            let notice = format!(
                "Migration complete! Copied {} tables ({} rows) to {} and updated data/db.json. Click \"Restart server now\" below to activate live traffic — your previous database stays intact as a backup.",
                report.tables_copied, report.rows_copied, report.target_engine
            );
            render(&state, &session, "", &notice, "").await
        }
        Err(AppError::Invalid(msg)) => {
            let raw = if form.target_engine == "postgres" {
                &form.postgres_url
            } else {
                &form.sqlite_path
            };
            render(&state, &session, raw, "", &msg).await
        }
        Err(err) => Err(err),
    }
}

pub async fn restart(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RestartDbForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    activity::record(
        &state.pool,
        &session.user.login,
        "database.restart",
        "Triggered one-click server restart from Database & Migration",
    )
    .await;

    trigger_graceful_restart(&state);
    render_restarting(
        "Restarting RustPress…",
        "Switching to the configured database engine and reconnecting live traffic. This page will reload automatically in 2 seconds.",
        "/admin/database?restarted=1",
    )
}

pub async fn revert(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RevertDbForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }

    match db_migrate::revert_to_previous(&state.data_dir).await {
        Ok(target) => {
            let label = db_migrate::describe_config(&target, &state.data_dir);
            activity::record(
                &state.pool,
                &session.user.login,
                "database.revert",
                &format!("Reverted database configuration to {label}"),
            )
            .await;

            let is_pg = crate::db::is_postgres();
            let needs_restart =
                (target.engine == "postgres" && !is_pg) || (target.engine == "sqlite" && is_pg);
            if form.restart_now == "1" && needs_restart {
                trigger_graceful_restart(&state);
                return render_restarting(
                    "Reverting database & restarting…",
                    &format!(
                        "Restored configuration to {label}. Reloading RustPress now — you will return to Database & Migration in 2 seconds."
                    ),
                    "/admin/database?restarted=1",
                );
            }

            let notice = if needs_restart {
                format!(
                    "Reverted data/db.json to {label}. Click \"Restart server now\" above to switch live traffic back."
                )
            } else {
                format!("Cancelled pending switch — RustPress will stay on {label}.")
            };
            render(&state, &session, "", &notice, "").await
        }
        Err(AppError::Invalid(msg)) => render(&state, &session, "", "", &msg).await,
        Err(err) => Err(err),
    }
}

fn trigger_graceful_restart(state: &AppState) {
    let notify = state.restart.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(180)).await;
        notify.notify_one();
    });
}

fn render_restarting(heading: &str, detail: &str, redirect_to: &str) -> Result<Response, AppError> {
    let html = RestartingTemplate {
        heading: heading.to_string(),
        detail: detail.to_string(),
        redirect_to: redirect_to.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}

fn resolve_sqlite_path(state: &AppState, raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        state.data_dir.join("rustpress.db")
    } else {
        PathBuf::from(trimmed)
    }
}

async fn render(
    state: &AppState,
    session: &users::Session,
    target_input: &str,
    notice: &str,
    error: &str,
) -> Result<Response, AppError> {
    let is_pg = crate::db::is_postgres();
    let env_override = std::env::var("RUSTPRESS_DATABASE")
        .ok()
        .is_some_and(|v| !v.is_empty());
    let saved = db_migrate::load_saved_config(&state.data_dir);
    let saved_engine = saved.as_ref().map(|s| s.engine.clone()).unwrap_or_default();
    let needs_restart =
        (saved_engine == "postgres" && !is_pg) || (saved_engine == "sqlite" && is_pg);
    let revert = db_migrate::revert_target(&state.data_dir);
    let (has_revert_target, revert_target_label, revert_target_engine, revert_saved_at) =
        match revert {
            Some(ref cfg) => (
                true,
                db_migrate::describe_config(cfg, &state.data_dir),
                if cfg.engine == "postgres" {
                    "PostgreSQL".to_string()
                } else {
                    "SQLite".to_string()
                },
                cfg.saved_at.clone(),
            ),
            None => (false, String::new(), String::new(), String::new()),
        };

    let db_location = if is_pg {
        if let Ok(env_url) = std::env::var("RUSTPRESS_DATABASE")
            && !env_url.is_empty()
        {
            db_migrate::mask_postgres_url(&env_url)
        } else if let Some(s) = &saved
            && s.engine == "postgres"
        {
            db_migrate::mask_postgres_url(&s.url)
        } else {
            "PostgreSQL".into()
        }
    } else {
        state.data_dir.join("rustpress.db").display().to_string()
    };
    let html = DatabaseTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "database",
        is_postgres: is_pg,
        active_engine: if is_pg { "PostgreSQL" } else { "SQLite" },
        schema_phase: crate::db::schema_phase(&state.pool).await?,
        total_rows: db_migrate::total_rows(&state.pool).await?,
        db_location,
        env_override,
        saved_engine,
        needs_restart,
        has_revert_target,
        revert_target_label,
        revert_target_engine,
        revert_saved_at,
        default_sqlite_path: state.data_dir.join("rustpress.db").display().to_string(),
        target_input: target_input.to_string(),
        notice: notice.to_string(),
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
