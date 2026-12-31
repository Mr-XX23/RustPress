use askama::Template;
use axum::extract::{Form, State};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::db_migrate::{self, SavedDbConfig};
use crate::error::AppError;
use crate::routes::see_other;
use crate::users;

#[derive(Template)]
#[template(path = "setup.html")]
struct SetupTemplate {
    error: String,
    notice: String,
    done_postgres: bool,
    db_engine: String,
    postgres_url: String,
    login: String,
    email: String,
    already_postgres: bool,
}

#[derive(Deserialize)]
pub struct SetupForm {
    login: String,
    email: String,
    password: String,
    #[serde(default)]
    db_engine: String,
    #[serde(default)]
    postgres_url: String,
}

#[derive(Deserialize)]
pub struct TestDbBody {
    postgres_url: String,
}

pub async fn get_setup(State(state): State<AppState>) -> Result<Response, AppError> {
    if users::user_count(&state.pool).await? > 0 {
        return Ok(see_other("/"));
    }
    let already_pg = crate::db::is_postgres();
    render_setup(
        "",
        "",
        false,
        if already_pg { "postgres" } else { "sqlite" },
        "",
        "",
        "",
        already_pg,
    )
}

pub async fn test_db(
    State(state): State<AppState>,
    axum::Json(body): axum::Json<TestDbBody>,
) -> Result<Response, AppError> {
    if users::user_count(&state.pool).await? > 0 {
        return Ok(axum::http::StatusCode::FORBIDDEN.into_response());
    }
    match db_migrate::connect_postgres(&body.postgres_url).await {
        Ok(pool) => {
            pool.close().await;
            Ok(axum::Json(serde_json::json!({
                "ok": true,
                "message": "Connected to PostgreSQL successfully."
            }))
            .into_response())
        }
        Err(AppError::Invalid(msg)) => Ok((
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "ok": false, "error": msg })),
        )
            .into_response()),
        Err(err) => Err(err),
    }
}

pub async fn post_setup(
    State(state): State<AppState>,
    Form(form): Form<SetupForm>,
) -> Result<Response, AppError> {
    if users::user_count(&state.pool).await? > 0 {
        return Ok(see_other("/"));
    }
    let already_pg = crate::db::is_postgres();
    let engine = if already_pg || form.db_engine == "postgres" {
        "postgres"
    } else {
        "sqlite"
    };
    if let Err(msg) = users::validate_setup(form.login.trim(), form.email.trim(), &form.password) {
        return render_setup(
            msg,
            "",
            false,
            engine,
            &form.postgres_url,
            &form.login,
            &form.email,
            already_pg,
        );
    }

    if engine == "postgres" && !already_pg {
        let pg_url = form.postgres_url.trim();
        let pg_pool = match db_migrate::initialize_postgres(pg_url).await {
            Ok(p) => p,
            Err(AppError::Invalid(msg)) => {
                return render_setup(
                    &msg,
                    "",
                    false,
                    "postgres",
                    pg_url,
                    &form.login,
                    &form.email,
                    false,
                );
            }
            Err(err) => return Err(err),
        };
        if users::user_count(&pg_pool).await? == 0 {
            users::create_admin(
                &pg_pool,
                form.login.trim(),
                form.email.trim(),
                &form.password,
            )
            .await?;
        }
        pg_pool.close().await;
        db_migrate::save_config(
            &state.data_dir,
            &SavedDbConfig {
                engine: "postgres".into(),
                url: pg_url.to_string(),
                path: String::new(),
                saved_at: crate::auth::now_rfc3339().unwrap_or_default(),
            },
        )?;
        return render_setup(
            "",
            "PostgreSQL schema initialized, admin account created, and saved to data/db.json. Restart RustPress now to boot directly onto PostgreSQL and sign in.",
            true,
            "postgres",
            "",
            &form.login,
            &form.email,
            false,
        );
    }

    users::create_admin(
        &state.pool,
        form.login.trim(),
        form.email.trim(),
        &form.password,
    )
    .await?;
    Ok(see_other("/admin/login"))
}

#[allow(clippy::too_many_arguments)]
fn render_setup(
    error: &str,
    notice: &str,
    done_postgres: bool,
    db_engine: &str,
    postgres_url: &str,
    login: &str,
    email: &str,
    already_postgres: bool,
) -> Result<Response, AppError> {
    let html = SetupTemplate {
        error: error.to_string(),
        notice: notice.to_string(),
        done_postgres,
        db_engine: db_engine.to_string(),
        postgres_url: postgres_url.to_string(),
        login: login.to_string(),
        email: email.to_string(),
        already_postgres,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
