use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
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
    std::env::temp_dir().join(format!("rustpress-phase41-{nanos}-{n}"))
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

async fn login(app: &axum::Router, login: &str, password: &str) -> String {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("login={login}&password={password}")))
                .unwrap(),
        )
        .await
        .unwrap();
    cookie_from(&response)
}

async fn save_item(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    path: &str,
    title: &str,
    slug: &str,
    status: &str,
) {
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title={title}&slug={slug}&body_markdown=Body&status={status}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
}

fn selected_ids(html: &str) -> Vec<String> {
    html.split("name=\"ids\" value=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next().map(str::to_string))
        .collect()
}

#[tokio::test]
async fn editor_filters_drafts_and_bulk_trashes_two_posts() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "40");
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
    let admin = login(&app, "admin", "password1").await;
    let admin_csrf = csrf_from_admin(&app, &admin).await;
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/users")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin)
                .body(Body::from(format!(
                    "csrf_token={admin_csrf}&login=editor&email=editor@example.com&password=password1&role=editor"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let cookie = login(&app, "editor", "password1").await;
    let csrf = csrf_from_admin(&app, &cookie).await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Live",
        "live-post",
        "published",
    )
    .await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Draft One",
        "draft-one",
        "draft",
    )
    .await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Draft Two",
        "draft-two",
        "draft",
    )
    .await;

    let drafts = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/posts?status=draft")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(drafts.contains("Draft One"));
    assert!(drafts.contains("Draft Two"));
    assert!(!drafts.contains("Live"));
    let ids = selected_ids(&drafts);
    assert_eq!(ids.len(), 2);

    let trashed = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts/bulk")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&status=draft&ids={}&ids={}",
                    ids[0], ids[1]
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trashed.status(), StatusCode::SEE_OTHER);

    let drafts = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/posts?status=draft")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(!drafts.contains("Draft One"));
    assert!(!drafts.contains("Draft Two"));

    let trash = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/posts?status=trash")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(trash.contains("Draft One"));
    assert!(trash.contains("Draft Two"));
    assert!(!trash.contains("Live"));

    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/pages",
        "About Draft",
        "about-draft",
        "draft",
    )
    .await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/pages",
        "About Live",
        "about-live",
        "published",
    )
    .await;
    let pages = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/pages?status=draft")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(pages.contains("About Draft"));
    assert!(!pages.contains("About Live"));
}
