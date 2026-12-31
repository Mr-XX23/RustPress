pub mod activity;
pub mod app_passwords;
pub mod assets;
pub mod auth;
pub mod comments;
pub mod config;
pub mod content;
pub mod db;
pub mod db_migrate;
pub mod error;
pub mod feed;
pub mod hooks;
pub mod i18n;
pub mod import;
pub mod jobs;
pub mod kit;
pub mod limits;
pub mod mail;
pub mod media;
pub mod menus;
pub mod operate;
pub mod plugins;
pub mod redirects;
pub mod render;
pub mod resets;
pub mod routes;
pub mod seo;
pub mod settings;
pub mod themes;
pub mod totp;
pub mod types;
pub mod users;
pub mod visual;

use std::path::PathBuf;
use std::sync::Arc;

use crate::db::Pool;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use tokio::sync::Notify;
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
    pub restart: Arc<Notify>,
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
        restart: Arc::new(Notify::new()),
    })
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(routes::operate::health))
        .route("/", get(routes::public::index))
        .route("/page/{page}", get(routes::public::index_page))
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
        .route("/wp-json", get(routes::wp::root))
        .route("/wp-json/wp/v2", get(routes::wp::v2_index))
        .route(
            "/wp-json/wp/v2/posts",
            get(routes::wp::posts).post(routes::wp::create_post),
        )
        .route(
            "/wp-json/wp/v2/posts/{id}",
            get(routes::wp::post)
                .post(routes::wp::update_post)
                .put(routes::wp::update_post)
                .patch(routes::wp::update_post)
                .delete(routes::wp::delete_post),
        )
        .route(
            "/wp-json/wp/v2/pages",
            get(routes::wp::pages).post(routes::wp::create_page),
        )
        .route(
            "/wp-json/wp/v2/pages/{id}",
            get(routes::wp::page)
                .post(routes::wp::update_page)
                .put(routes::wp::update_page)
                .patch(routes::wp::update_page)
                .delete(routes::wp::delete_page),
        )
        .route(
            "/wp-json/wp/v2/media",
            get(routes::wp::media).post(routes::wp::upload_media),
        )
        .route(
            "/wp-json/wp/v2/media/{id}",
            get(routes::wp::media_item)
                .post(routes::wp::update_media)
                .put(routes::wp::update_media)
                .delete(routes::wp::delete_media),
        )
        .route(
            "/wp-json/wp/v2/categories",
            get(routes::wp::categories).post(routes::wp::create_category),
        )
        .route(
            "/wp-json/wp/v2/categories/{id}",
            get(routes::wp::category)
                .post(routes::wp::update_category)
                .put(routes::wp::update_category)
                .delete(routes::wp::delete_category),
        )
        .route(
            "/wp-json/wp/v2/tags",
            get(routes::wp::tags).post(routes::wp::create_tag),
        )
        .route(
            "/wp-json/wp/v2/tags/{id}",
            get(routes::wp::tag)
                .post(routes::wp::update_tag)
                .put(routes::wp::update_tag)
                .delete(routes::wp::delete_tag),
        )
        .route(
            "/wp-json/wp/v2/comments",
            get(routes::wp::list_comments).post(routes::wp::create_comment),
        )
        .route(
            "/wp-json/wp/v2/comments/{id}",
            post(routes::wp::update_comment)
                .put(routes::wp::update_comment)
                .delete(routes::wp::delete_comment),
        )
        .route("/wp-json/wp/v2/users", get(routes::wp::list_users))
        .route("/wp-json/wp/v2/users/me", get(routes::wp::user_me))
        .route("/wp-json/wp/v2/users/{id}", get(routes::wp::show_user))
        .route("/wp-json/wp/v2/types", get(routes::wp::wp_types))
        .route("/wp-json/wp/v2/taxonomies", get(routes::wp::wp_taxonomies))
        .route(
            "/wp-json/wp/v2/settings",
            get(routes::wp::get_settings).post(routes::wp::update_settings),
        )
        .route("/wp-json/wp/v2/search", get(routes::wp::search))
        .route("/robots.txt", get(routes::discover::robots))
        .route("/sitemap.xml", get(routes::discover::sitemap))
        .route("/oembed", get(routes::discover::oembed))
        .route("/search", get(routes::public::search))
        .route("/feed", get(routes::public::feed))
        .route("/author/{login}", get(routes::public::author))
        .route(
            "/author/{login}/page/{page}",
            get(routes::public::author_page),
        )
        .route("/category/{slug}", get(routes::public::category))
        .route(
            "/category/{slug}/page/{page}",
            get(routes::public::category_page),
        )
        .route("/category/{slug}/feed", get(routes::public::category_feed))
        .route("/tag/{slug}", get(routes::public::tag))
        .route("/tag/{slug}/page/{page}", get(routes::public::tag_page))
        .route("/tag/{slug}/feed", get(routes::public::tag_feed))
        .route("/static/app.css", get(assets::css))
        .route("/static/app.js", get(assets::js))
        .route("/static/theme.js", get(assets::theme_js))
        .route("/static/fonts/plus-jakarta.ttf", get(assets::font))
        .route("/static/admin.css", get(assets::admin_css))
        .route("/static/admin.js", get(assets::admin_js))
        .route(
            "/static/visual-editor.css",
            get(routes::visual::public_asset_css),
        )
        .route("/static/visual-editor.js", get(routes::visual::public_js))
        .route(
            "/static/visual-editor-admin.css",
            get(routes::visual::editor_css),
        )
        .route(
            "/static/visual-editor-admin.js",
            get(routes::visual::editor_js),
        )
        .route("/theme.css", get(routes::themes::css))
        .route("/visual/theme.css", get(routes::visual::theme_css))
        .route("/visual/posts/{id}/css", get(routes::visual::public_css))
        .route("/visual/forms", post(routes::visual::submit_form))
        .route("/visual/pledge", post(routes::visual::submit_pledge))
        .route("/admin/visual", get(routes::visual::library))
        .route(
            "/admin/visual/settings",
            post(routes::visual::save_form_settings),
        )
        .route(
            "/admin/visual/forms.csv",
            get(routes::visual::export_forms_csv),
        )
        .route(
            "/admin/visual/preview-data",
            get(routes::visual::preview_data),
        )
        .route("/admin/visual/media", get(routes::visual::media_json))
        .route(
            "/admin/visual/templates",
            get(routes::visual::list_templates_json).post(routes::visual::save_template),
        )
        .route(
            "/admin/visual/templates/{id}",
            get(routes::visual::edit_template),
        )
        .route(
            "/admin/visual/templates/{id}/document",
            get(routes::visual::get_template_document).post(routes::visual::save_template_document),
        )
        .route(
            "/admin/visual/templates/{id}/rename",
            post(routes::visual::rename_template),
        )
        .route(
            "/admin/visual/templates/{id}/delete",
            post(routes::visual::delete_template),
        )
        .route(
            "/admin/visual/starters",
            post(routes::visual::install_starters),
        )
        .route("/admin/visual/assign", post(routes::visual::assign))
        .route("/admin/visual/unassign", post(routes::visual::unassign))
        .route("/admin/visual/{id}", get(routes::visual::editor))
        .route(
            "/admin/visual/{id}/document",
            get(routes::visual::get_document).post(routes::visual::save_document),
        )
        .route(
            "/admin/visual/{id}/export",
            get(routes::visual::export_document).post(routes::visual::export_live),
        )
        .route("/admin/visual/{id}/preview", get(routes::visual::preview))
        .route(
            "/admin/visual/{id}/preview.css",
            get(routes::visual::preview_css),
        )
        .route("/uploads/{*path}", get(routes::public::uploads))
        .route(
            "/admin/media",
            get(routes::media::library).post(routes::media::upload),
        )
        .route("/admin/media/json", post(routes::media::upload_json))
        .route("/admin/media/{id}", post(routes::media::update))
        .route("/admin/media/{id}/delete", post(routes::media::delete_item))
        .route(
            "/setup",
            get(routes::setup::get_setup).post(routes::setup::post_setup),
        )
        .route("/setup/test-db", post(routes::setup::test_db))
        .route(
            "/register",
            get(routes::accounts::get_register).post(routes::accounts::post_register),
        )
        .route("/register/verify", get(routes::accounts::verify_register))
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
        .route(
            "/admin/posts/{id}/quick-edit",
            post(routes::posts::quick_edit_post),
        )
        .route(
            "/admin/posts/{id}/autosave",
            post(routes::posts::autosave_post),
        )
        .route("/admin/posts/{id}/trash", post(routes::posts::trash_post))
        .route(
            "/admin/posts/{id}/untrash",
            post(routes::posts::untrash_post),
        )
        .route("/admin/posts/{id}/delete", post(routes::posts::delete_post))
        .route(
            "/admin/posts/{id}/preview",
            get(routes::posts::preview_post),
        )
        .route(
            "/admin/posts/{id}/revisions/{revision_id}/restore",
            post(routes::posts::restore_post),
        )
        .route(
            "/admin/categories",
            get(routes::terms::list_categories).post(routes::terms::create_category),
        )
        .route(
            "/admin/categories/{id}",
            post(routes::terms::update_category),
        )
        .route(
            "/admin/categories/{id}/delete",
            post(routes::terms::delete_category),
        )
        .route(
            "/admin/tags",
            get(routes::terms::list_tags).post(routes::terms::create_tag),
        )
        .route("/admin/tags/{id}", post(routes::terms::update_tag))
        .route("/admin/tags/{id}/delete", post(routes::terms::delete_tag))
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
        .route(
            "/admin/pages/{id}/quick-edit",
            post(routes::posts::quick_edit_page),
        )
        .route(
            "/admin/pages/{id}/autosave",
            post(routes::posts::autosave_page),
        )
        .route("/admin/pages/{id}/trash", post(routes::posts::trash_page))
        .route(
            "/admin/pages/{id}/untrash",
            post(routes::posts::untrash_page),
        )
        .route("/admin/pages/{id}/delete", post(routes::posts::delete_page))
        .route(
            "/admin/pages/{id}/preview",
            get(routes::posts::preview_page),
        )
        .route(
            "/admin/pages/{id}/revisions/{revision_id}/restore",
            post(routes::posts::restore_page),
        )
        .route("/admin/comments", get(routes::comments::list))
        .route("/admin/comments/{id}/reply", post(routes::comments::reply))
        .route(
            "/admin/comments/{id}/{action}",
            post(routes::comments::moderate),
        )
        .route(
            "/admin/profile",
            get(routes::accounts::get_profile).post(routes::accounts::post_profile),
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
            "/admin/themes/customize",
            post(routes::themes::post_customizer),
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
        .route("/admin/export/kit", get(routes::import::export_kit))
        .route(
            "/admin/import/kit",
            post(routes::import::import_kit)
                .layer(DefaultBodyLimit::max(crate::kit::MAX_KIT_BYTES + 64 * 1024)),
        )
        .route(
            "/admin/redirects",
            get(routes::redirects::index).post(routes::redirects::create),
        )
        .route(
            "/admin/redirects/{id}/delete",
            post(routes::redirects::delete),
        )
        .route(
            "/admin/update",
            get(routes::operate::update_page).post(routes::operate::download_update),
        )
        .route("/admin/health", get(routes::operate::admin_health))
        .route("/admin/health/test-mail", post(routes::operate::test_mail))
        .route("/admin/database", get(routes::database::index))
        .route("/admin/database/test", post(routes::database::test_target))
        .route("/admin/database/migrate", post(routes::database::migrate))
        .route("/admin/database/restart", post(routes::database::restart))
        .route("/admin/database/revert", post(routes::database::revert))
        .route("/admin/activity", get(routes::operate::activity_log))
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
            "/admin/plugins/{id}/delete",
            post(routes::plugins::delete_plugin),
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
            "/{year}/{month}/page/{page}",
            get(routes::public::date_year_month_page),
        )
        .route("/{year}/{month}", get(routes::public::date_year_month))
        .route("/{slug}/page/{page}", get(routes::public::by_slug_page))
        .route(
            "/{slug}",
            get(routes::public::by_slug).post(routes::public::unlock_slug),
        )
        .fallback(routes::public::missing)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            routes::redirects::redirect_middleware,
        ))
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
