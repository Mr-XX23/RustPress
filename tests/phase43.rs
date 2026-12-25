use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::db;
use rustpress::{build_state, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rustpress-phase43-{nanos}-{n}"))
}

async fn body_string(response: axum::http::Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn cookie_from(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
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

async fn get_json(app: &axum::Router, uri: &str) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    (status, body_string(response).await)
}

#[tokio::test]
async fn wp_json_reads_published_content_and_creates_a_draft() {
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

    for (uri, body) in [
        (
            "/admin/posts",
            format!(
                "csrf_token={csrf}&title=Live+Post&slug=live-post&body_markdown=Visible&status=published&scheduled_at=&categories=News&tags=Rust"
            ),
        ),
        (
            "/admin/posts",
            format!(
                "csrf_token={csrf}&title=Hidden+Draft&slug=hidden-draft&body_markdown=Secret&status=draft&scheduled_at=&categories=&tags="
            ),
        ),
        (
            "/admin/pages",
            format!(
                "csrf_token={csrf}&title=Live+Page&slug=live-page&body_markdown=About&status=published&scheduled_at=&categories=&tags="
            ),
        ),
    ] {
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::SEE_OTHER);
    }

    sqlx::query(
        "INSERT INTO media (owner_id, filename, original_name, mime, bytes, rel_path, alt, created_at)
         VALUES (1, 'photo.png', 'photo.png', 'image/png', 12, 'photo.png', 'A photo', '2026-12-25T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (status, posts) = get_json(&app, "/wp-json/wp/v2/posts").await;
    assert_eq!(status, StatusCode::OK);
    assert!(posts.contains("\"rendered\":\"Live Post\""));
    assert!(posts.contains("\"status\":\"publish\""));
    assert!(posts.contains("\"type\":\"post\""));
    assert!(!posts.contains("Hidden Draft"));

    let (status, pages) = get_json(&app, "/wp-json/wp/v2/pages").await;
    assert_eq!(status, StatusCode::OK);
    assert!(pages.contains("\"rendered\":\"Live Page\""));
    assert!(!pages.contains("Live Post"));

    let (status, media) = get_json(&app, "/wp-json/wp/v2/media").await;
    assert_eq!(status, StatusCode::OK);
    assert!(media.contains("photo.png"));
    assert!(media.contains("image/png"));
    assert!(media.contains("/uploads/photo.png"));

    let (status, categories) = get_json(&app, "/wp-json/wp/v2/categories").await;
    assert_eq!(status, StatusCode::OK);
    assert!(categories.contains("\"name\":\"News\""));
    assert!(categories.contains("\"taxonomy\":\"category\""));

    let (status, tags) = get_json(&app, "/wp-json/wp/v2/tags").await;
    assert_eq!(status, StatusCode::OK);
    assert!(tags.contains("\"name\":\"Rust\""));
    assert!(tags.contains("\"taxonomy\":\"post_tag\""));

    let legacy = get_json(&app, "/api/v1/posts").await;
    assert_eq!(legacy.0, StatusCode::OK);
    assert!(legacy.1.contains("Live Post"));
    assert!(legacy.1.contains("body_markdown"));

    let created_password = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/passwords")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!("csrf_token={csrf}&name=wp")))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let secret = created_password
        .split("New application password: <code>")
        .nth(1)
        .unwrap()
        .split("</code>")
        .next()
        .unwrap();
    let auth = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("admin:{secret}"))
    );

    let denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/posts")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"title":"WP Draft","content":"From REST","status":"draft"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/posts")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, &auth)
                .body(Body::from(
                    r#"{"title":"WP Draft","content":"From REST","status":"draft"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = body_string(created).await;
    assert!(created.contains("\"rendered\":\"WP Draft\""));
    assert!(created.contains("\"status\":\"draft\""));

    let stored: String = sqlx::query_scalar("SELECT status FROM posts WHERE title = 'WP Draft'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "draft");

    let (_, public) = get_json(&app, "/wp-json/wp/v2/posts").await;
    assert!(!public.contains("WP Draft"));

    assert_eq!(db::schema_phase(&pool).await.unwrap(), "40");
    let _ = std::fs::remove_dir_all(dir);
}
