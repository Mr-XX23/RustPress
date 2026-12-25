use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::db;
use rustpress::plugins;
use rustpress::{build_state, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rustpress-phase45-{nanos}-{n}"))
}

async fn body_string(response: axum::http::Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn cookie_from(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|value| {
            let raw = value.to_str().ok()?;
            if raw.starts_with("rustpress_session=") && !raw.starts_with("rustpress_session=;") {
                Some(raw.split(';').next()?.to_string())
            } else {
                None
            }
        })
        .expect("session cookie")
}

async fn csrf_from_admin(app: &axum::Router, cookie: &str) -> String {
    let admin = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let html = body_string(admin).await;
    html.split("name=\"csrf_token\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string()
}

async fn editor_html(app: &axum::Router, cookie: &str) -> String {
    let page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/posts/new")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    body_string(page).await
}

#[tokio::test]
async fn sample_plugin_replaces_the_markdown_editor_until_disabled() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let app = router(state);

    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/setup")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "login=admin&email=admin@example.com&password=password1",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("login=admin&password=password1"))
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = cookie_from(&login);
    let csrf = csrf_from_admin(&app, &cookie).await;

    let before = editor_html(&app, &cookie).await;
    assert!(before.contains("Markdown formatting"));
    assert!(!before.contains("Sample editor"));

    let wat = include_str!("../plugins/sample-editor.wat");
    let wasm = wat::parse_str(wat).unwrap();
    plugins::install(
        &pool,
        &dir,
        "sample-editor",
        "Sample editor",
        "0.1.0",
        &wasm,
    )
    .await
    .unwrap();

    let enabled = editor_html(&app, &cookie).await;
    assert!(enabled.contains("Sample editor"));
    assert!(enabled.contains("name=\"body_markdown\""));
    assert!(!enabled.contains("Markdown formatting"));

    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Plugin+Body&slug=plugin-body&body_markdown=Still+markdown&status=draft&scheduled_at=&categories=&tags="
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::SEE_OTHER);
    let stored: String =
        sqlx::query_scalar("SELECT body_markdown FROM posts WHERE slug = 'plugin-body'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, "Still markdown");

    plugins::set_enabled(&pool, "sample-editor", false)
        .await
        .unwrap();
    let restored = editor_html(&app, &cookie).await;
    assert!(restored.contains("Markdown formatting"));
    assert!(!restored.contains("Sample editor"));

    assert_eq!(db::schema_phase(&pool).await.unwrap(), "40");
    let _ = std::fs::remove_dir_all(dir);
}
