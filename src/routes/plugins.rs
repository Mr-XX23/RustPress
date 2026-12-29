use askama::Template;
use axum::extract::{Multipart, Path, State};
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::plugins::{self, Plugin};
use crate::routes::{csrf_ok, current_session, forbidden, see_other};
use crate::users;

#[derive(Template)]
#[template(path = "admin_plugins.html")]
struct PluginsTemplate {
    login: String,
    csrf_token: String,
    nav: &'static str,
    items: Vec<Plugin>,
    publish_runs: String,
    error: String,
}

#[derive(Deserialize)]
pub struct ToggleForm {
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
    render(&state, &session, "", "").await
}

pub async fn install(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }

    let mut csrf_token = String::new();
    let mut plugin_id = String::new();
    let mut name = String::new();
    let mut version = String::new();
    let mut wasm_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?
    {
        match field.name().unwrap_or("") {
            "csrf_token" => {
                csrf_token = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "plugin_id" => {
                plugin_id = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "name" => {
                name = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "version" => {
                version = field
                    .text()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
            }
            "wasm" => {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| AppError::Invalid("Could not read the upload.".into()))?;
                wasm_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }

    if !csrf_ok(&csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    let Some(bytes) = wasm_bytes else {
        return render(&state, &session, "", "Choose a WASM file.").await;
    };

    match plugins::install(
        &state.pool,
        &state.data_dir,
        &plugin_id,
        &name,
        &version,
        &bytes,
    )
    .await
    {
        Ok(()) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "plugin.install",
                &format!("Installed plugin {plugin_id} ({version})"),
            )
            .await;
            render(&state, &session, "", "").await
        }
        Err(AppError::Invalid(msg)) => render(&state, &session, "", &msg).await,
        Err(err) => Err(err),
    }
}

pub async fn enable(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    axum::Form(form): axum::Form<ToggleForm>,
) -> Result<Response, AppError> {
    toggle(&state, &headers, &id, &form, true).await
}

pub async fn disable(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    axum::Form(form): axum::Form<ToggleForm>,
) -> Result<Response, AppError> {
    toggle(&state, &headers, &id, &form, false).await
}

pub async fn delete_plugin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    axum::Form(form): axum::Form<ToggleForm>,
) -> Result<Response, AppError> {
    let Some(session) = current_session(&state, &headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) || !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    match plugins::uninstall(&state.pool, &state.data_dir, &id).await {
        Ok(()) => {
            crate::activity::record(
                &state.pool,
                &session.user.login,
                "plugin.uninstall",
                &format!("Uninstalled plugin {id}"),
            )
            .await;
            render(&state, &session, "", "").await
        }
        Err(AppError::Invalid(msg)) => render(&state, &session, "", &msg).await,
        Err(err) => Err(err),
    }
}

async fn toggle(
    state: &AppState,
    headers: &HeaderMap,
    id: &str,
    form: &ToggleForm,
    enabled: bool,
) -> Result<Response, AppError> {
    let Some(session) = current_session(state, headers).await? else {
        return Ok(see_other("/admin/login"));
    };
    if !users::is_admin(&session.user) {
        return Ok(forbidden());
    }
    if !csrf_ok(&form.csrf_token, &session.csrf_token) {
        return Ok(forbidden());
    }
    plugins::set_enabled(&state.pool, id, enabled).await?;
    let state_word = if enabled { "Enabled" } else { "Disabled" };
    crate::activity::record(
        &state.pool,
        &session.user.login,
        "plugin.toggle",
        &format!("{state_word} plugin {id}"),
    )
    .await;
    render(state, &session, "", "").await
}

async fn render(
    state: &AppState,
    session: &users::Session,
    _notice: &str,
    error: &str,
) -> Result<Response, AppError> {
    let items = plugins::list(&state.pool).await?;
    let raw_runs = crate::settings::get_raw(&state.pool, "plugin_publish_runs")
        .await
        .unwrap_or_default();
    let publish_runs = if raw_runs.is_empty() {
        "0".into()
    } else {
        raw_runs
    };
    let html = PluginsTemplate {
        login: session.user.login.clone(),
        csrf_token: session.csrf_token.clone(),
        nav: "plugins",
        items,
        publish_runs,
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
