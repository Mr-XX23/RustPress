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
    std::env::temp_dir().join(format!("rustpress-phase47-{nanos}-{n}"))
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

#[tokio::test]
async fn visual_editor_plugin_publishes_a_separate_document() {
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

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Builder+Page&slug=builder-page&body_markdown=Markdown+stays&status=published&scheduled_at=&categories=&tags="
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
    let post_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'builder-page'")
        .fetch_one(&pool)
        .await
        .unwrap();

    let before = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/builder-page")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let before_html = body_string(before).await;
    assert!(before_html.contains("Markdown stays"));
    assert!(!before_html.contains("Built visually"));

    plugins::set_enabled(&pool, "visual-editor", true)
        .await
        .unwrap();

    let edit = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/pages/{post_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let edit_html = body_string(edit).await;
    assert!(edit_html.contains("Edit with Visual Editor"));
    assert!(edit_html.contains("Markdown formatting"));

    let document = serde_json::json!({
        "csrf_token": csrf,
        "document": {
            "version": 1,
            "elements": [{
                "id": "s1",
                "kind": "section",
                "children": [{
                    "id": "c1",
                    "kind": "column",
                    "settings": { "width": "100" },
                    "children": [{
                        "id": "h1",
                        "kind": "widget",
                        "widget": "heading",
                        "settings": { "text": "Built visually", "tag": "h2" }
                    }, {
                        "id": "x1",
                        "kind": "widget",
                        "widget": "html",
                        "settings": { "html": "<p>Safe block</p><script>alert(1)</script>" }
                    }]
                }]
            }]
        }
    });
    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/visual/{post_id}/document"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(document.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);

    let public = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/builder-page")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let public_html = body_string(public).await;
    assert!(public_html.contains("Built visually"));
    assert!(public_html.contains("Safe block"));
    assert!(!public_html.contains("<script>alert(1)</script>"));
    assert!(!public_html.contains("Markdown stays"));

    let stored: String = sqlx::query_scalar("SELECT body_markdown FROM posts WHERE id = $1")
        .bind(post_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "Markdown stays");

    plugins::set_enabled(&pool, "visual-editor", false)
        .await
        .unwrap();
    let restored = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/builder-page")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let restored_html = body_string(restored).await;
    assert!(restored_html.contains("Markdown stays"));
    assert!(!restored_html.contains("Built visually"));

    assert_eq!(db::schema_phase(&pool).await.unwrap(), "42");
    let _ = std::fs::remove_dir_all(dir);
}
