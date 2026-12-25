use askama::Template;
use axum::extract::{Form, State};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::error::AppError;
use crate::routes::see_other;
use crate::users;

#[derive(Template)]
#[template(path = "setup.html")]
struct SetupTemplate {
    error: String,
}

#[derive(Deserialize)]
pub struct SetupForm {
    login: String,
    email: String,
    password: String,
}

pub async fn get_setup(State(state): State<AppState>) -> Result<Response, AppError> {
    if users::user_count(&state.pool).await? > 0 {
        return Ok(see_other("/"));
    }
    render_setup("")
}

pub async fn post_setup(
    State(state): State<AppState>,
    Form(form): Form<SetupForm>,
) -> Result<Response, AppError> {
    if users::user_count(&state.pool).await? > 0 {
        return Ok(see_other("/"));
    }
    if let Err(msg) = users::validate_setup(form.login.trim(), form.email.trim(), &form.password) {
        return render_setup(msg);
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

fn render_setup(error: &str) -> Result<Response, AppError> {
    let html = SetupTemplate {
        error: error.to_string(),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html).into_response())
}
