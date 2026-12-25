use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase11-{nanos}"))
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

async fn create_post(app: &axum::Router, cookie: &str, csrf: &str, body: &str) {
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, cookie)
                .body(Body::from(format!("csrf_token={csrf}&{body}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn feeds_and_fts_show_published_posts_only() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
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

    create_post(
        &app,
        &cookie,
        &csrf,
        "title=Live+Feed&slug=live-feed&body_markdown=UniqueZebra+body&status=published&categories=News&tags=Release",
    )
    .await;
    create_post(
        &app,
        &cookie,
        &csrf,
        "title=Hidden+Draft&slug=hidden-draft&body_markdown=UniqueZebra+draft&status=draft&categories=News&tags=Release",
    )
    .await;
    create_post(
        &app,
        &cookie,
        &csrf,
        "title=Other+Term&slug=other-term&body_markdown=Other+body&status=published&categories=Sports&tags=Game",
    )
    .await;

    let feed = app
        .clone()
        .oneshot(Request::builder().uri("/feed").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(feed.status(), StatusCode::OK);
    assert_eq!(
        feed.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/rss+xml; charset=utf-8"
    );
    let feed_xml = body_string(feed).await;
    assert!(feed_xml.contains("<rss version=\"2.0\">"));
    assert!(feed_xml.contains("<title>Live Feed</title>"));
    assert!(feed_xml.contains("http://127.0.0.1:8080/live-feed"));
    assert!(feed_xml.contains("<title>Other Term</title>"));
    assert!(!feed_xml.contains("Hidden Draft"));

    let category_feed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/category/news/feed")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(category_feed.status(), StatusCode::OK);
    let category_xml = body_string(category_feed).await;
    assert!(category_xml.contains("<title>Live Feed</title>"));
    assert!(!category_xml.contains("Other Term"));
    assert!(!category_xml.contains("Hidden Draft"));

    let tag_feed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/tag/release/feed")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tag_feed.status(), StatusCode::OK);
    let tag_xml = body_string(tag_feed).await;
    assert!(tag_xml.contains("<title>Live Feed</title>"));
    assert!(!tag_xml.contains("Other Term"));

    let missing = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/category/missing/feed")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let search = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/search?q=UniqueZebra")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search.status(), StatusCode::OK);
    let search_html = body_string(search).await;
    assert!(search_html.contains("Live Feed"));
    assert!(!search_html.contains("Hidden Draft"));

    let injected = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/search?q=%22%20OR%20Hidden")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(injected.status(), StatusCode::OK);
    let injected_html = body_string(injected).await;
    assert!(!injected_html.contains("Hidden Draft"));

    let _ = std::fs::remove_dir_all(dir);
}
