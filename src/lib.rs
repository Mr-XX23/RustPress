pub mod app_passwords;
pub mod assets;
pub mod auth;
pub mod comments;
pub mod config;
pub mod content;
pub mod db;
pub mod error;
pub mod feed;
pub mod hooks;
pub mod i18n;
pub mod import;
pub mod jobs;
pub mod limits;
pub mod mail;
pub mod media;
pub mod menus;
pub mod operate;
pub mod plugins;
pub mod render;
pub mod resets;
pub mod routes;
pub mod settings;
pub mod themes;
pub mod totp;
pub mod types;
pub mod users;

use std::path::PathBuf;

use crate::db::Pool;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::AppError;
use crate::media::MAX_UPLOAD_BYTES;

#[derive(Clone)]
pub struct AppState {
    pub pool: Pool,
    pub cookie_secure: bool,
    pub data_dir: PathBuf,
    pub public_url: String,
    pub themes_dir: PathBuf,
    pub update_url: String,
    pub limits: crate::limits::RateLimits,
}

pub async fn build_state(config: Config) -> Result<AppState, AppError> {
    let cookie_secure = config.cookie_secure;
    let data_dir = config.data_dir.clone();
    let public_url = config.public_url.clone();
    let themes_dir = config.themes_dir.clone();
    let update_url = config.update_url.clone();
    let pool = db::connect(&config).await?;
    Ok(AppState {
        pool,
        cookie_secure,
        data_dir,
        public_url,
        themes_dir,
        update_url,
        limits: crate::limits::RateLimits::default(),
    })
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(routes::operate::health))
        .route("/", get(routes::public::index))
        .route(
            "/api/v1/posts",
            get(routes::api::posts).post(routes::api::create_post),
        )
        .route(
            "/api/v1/posts/{id}",
            axum::routing::put(routes::api::update_post),
        )
        .route(
            "/api/v1/pages",
            get(routes::api::pages).post(routes::api::create_page),
        )
        .route(
            "/api/v1/pages/{id}",
            axum::routing::put(routes::api::update_page),
        )
        .route(
            "/wp-json/wp/v2/posts",
            get(routes::wp::posts).post(routes::wp::create_post),
        )
        .route("/wp-json/wp/v2/posts/{id}", get(routes::wp::post))
        .route("/wp-json/wp/v2/pages", get(routes::wp::pages))
        .route("/wp-json/wp/v2/pages/{id}", get(routes::wp::page))
        .route("/wp-json/wp/v2/media", get(routes::wp::media))
        .route("/wp-json/wp/v2/media/{id}", get(routes::wp::media_item))
        .route("/wp-json/wp/v2/categories", get(routes::wp::categories))
        .route("/wp-json/wp/v2/categories/{id}", get(routes::wp::category))
        .route("/wp-json/wp/v2/tags", get(routes::wp::tags))
        .route("/wp-json/wp/v2/tags/{id}", get(routes::wp::tag))
        .route("/sitemap.xml", get(routes::discover::sitemap))
        .route("/oembed", get(routes::discover::oembed))
        .route("/search", get(routes::public::search))
        .route("/feed", get(routes::public::feed))
        .route("/category/{slug}", get(routes::public::category))
        .route("/category/{slug}/feed", get(routes::public::category_feed))
        .route("/tag/{slug}", get(routes::public::tag))
        .route("/tag/{slug}/feed", get(routes::public::tag_feed))
        .route("/static/app.css", get(assets::css))
        .route("/static/app.js", get(assets::js))
        .route("/theme.css", get(routes::themes::css))
        .route("/uploads/{*path}", get(routes::public::uploads))
        .route(
            "/admin/media",
            get(routes::media::library).post(routes::media::upload),
        )
        .route(
            "/setup",
            get(routes::setup::get_setup).post(routes::setup::post_setup),
        )
        .route(
            "/admin/login",
            get(routes::admin::get_login).post(routes::admin::post_login),
        )
        .route(
            "/admin/login/totp",
            get(routes::admin::get_totp_login).post(routes::admin::post_totp_login),
        )
        .route(
            "/admin/reset",
            get(routes::reset::get_request).post(routes::reset::post_request),
        )
        .route(
            "/admin/reset/confirm",
            get(routes::reset::get_confirm).post(routes::reset::post_confirm),
        )
        .route("/admin", get(routes::admin::dashboard))
        .route("/admin/logout", post(routes::admin::post_logout))
        .route(
            "/admin/posts",
            get(routes::posts::list_posts).post(routes::posts::create_post),
        )
        .route("/admin/posts/new", get(routes::posts::new_post))
        .route("/admin/posts/bulk", post(routes::posts::bulk_posts))
        .route(
            "/admin/posts/{id}",
            get(routes::posts::edit_post).post(routes::posts::update_post),
        )
        .route("/admin/posts/{id}/trash", post(routes::posts::trash_post))
        .route(
            "/admin/posts/{id}/revisions/{revision_id}/restore",
            post(routes::posts::restore_post),
        )
        .route(
            "/admin/pages",
            get(routes::posts::list_pages).post(routes::posts::create_page),
        )
        .route("/admin/pages/new", get(routes::posts::new_page))
        .route("/admin/pages/bulk", post(routes::posts::bulk_pages))
        .route(
            "/admin/pages/{id}",
            get(routes::posts::edit_page).post(routes::posts::update_page),
        )
        .route("/admin/pages/{id}/trash", post(routes::posts::trash_page))
        .route(
            "/admin/pages/{id}/revisions/{revision_id}/restore",
            post(routes::posts::restore_page),
        )
        .route("/admin/comments", get(routes::comments::list))
        .route(
            "/admin/comments/{id}/{action}",
            post(routes::comments::moderate),
        )
        .route(
            "/admin/users",
            get(routes::accounts::list).post(routes::accounts::create),
        )
        .route("/admin/users/new", get(routes::accounts::new_user))
        .route(
            "/admin/users/{id}",
            get(routes::accounts::edit).post(routes::accounts::update),
        )
        .route("/admin/users/{id}/delete", post(routes::accounts::delete))
        .route(
            "/admin/settings",
            get(routes::settings::get_settings).post(routes::settings::post_settings),
        )
        .route(
            "/admin/menus",
            get(routes::menus::get_menus).post(routes::menus::add_item),
        )
        .route("/admin/menus/{id}/delete", post(routes::menus::delete_item))
        .route("/admin/menus/{id}/up", post(routes::menus::move_up))
        .route("/admin/menus/{id}/down", post(routes::menus::move_down))
        .route(
            "/admin/types",
            get(routes::types::index).post(routes::types::create_type),
        )
        .route("/admin/types/fields", post(routes::types::create_field))
        .route("/admin/taxonomies", post(routes::types::create_taxonomy))
        .route(
            "/admin/types/{slug}",
            get(routes::types::list_items).post(routes::types::save_new),
        )
        .route("/admin/types/{slug}/new", get(routes::types::new_item))
        .route(
            "/admin/types/{slug}/{id}",
            get(routes::types::edit_item).post(routes::types::save_existing),
        )
        .route(
            "/admin/themes",
            get(routes::themes::get_themes).post(routes::themes::post_themes),
        )
        .route(
            "/admin/passwords",
            get(routes::passwords::index).post(routes::passwords::create),
        )
        .route(
            "/admin/passwords/{id}/revoke",
            post(routes::passwords::revoke),
        )
        .route(
            "/admin/import",
            get(routes::import::index).post(routes::import::import_file),
        )
        .route("/admin/export", get(routes::import::export))
        .route(
            "/admin/update",
            get(routes::operate::update_page).post(routes::operate::download_update),
        )
        .route(
            "/admin/plugins",
            get(routes::plugins::index).post(routes::plugins::install),
        )
        .route("/admin/plugins/{id}/enable", post(routes::plugins::enable))
        .route(
            "/admin/plugins/{id}/disable",
            post(routes::plugins::disable),
        )
        .route(
            "/admin/security",
            get(routes::security::index).post(routes::security::begin_setup),
        )
        .route(
            "/admin/security/confirm",
            post(routes::security::confirm_setup),
        )
        .route("/admin/security/disable", post(routes::security::disable))
        .route("/{slug}/comment", post(routes::public::submit_comment))
        .route(
            "/post/{slug}",
            get(routes::public::by_post_slug).post(routes::public::unlock_post_slug),
        )
        .route(
            "/{year}/{month}/{day}/{slug}",
            get(routes::public::by_date).post(routes::public::unlock_date),
        )
        .route(
            "/{slug}",
            get(routes::public::by_slug).post(routes::public::unlock_slug),
        )
        .fallback(routes::public::missing)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            routes::setup_gate,
        ))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES + 64 * 1024))
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &axum::http::Request<axum::body::Body>| {
                tracing::info_span!(
                    "request",
                    method = %request.method(),
                    path = %request.uri().path(),
                )
            },
        ))
        .layer(middleware::from_fn(routes::security_headers))
        .with_state(state)
}
