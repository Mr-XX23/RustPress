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
    std::env::temp_dir().join(format!("rustpress-phase44-{nanos}-{n}"))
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

#[tokio::test]
async fn sitemap_and_oembed_show_published_content() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let public_url = state.public_url.clone();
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
                "csrf_token={csrf}&title=Live+Post&slug=live-post&body_markdown=Visible&status=published&scheduled_at=&categories=&tags="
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

    let sitemap = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/sitemap.xml")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sitemap.status(), StatusCode::OK);
    assert_eq!(
        sitemap.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/xml; charset=utf-8"
    );
    let sitemap = body_string(sitemap).await;
    assert!(sitemap.contains(&format!("{public_url}/live-post")));
    assert!(sitemap.contains(&format!("{public_url}/live-page")));
    assert!(!sitemap.contains("hidden-draft"));

    let embed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/oembed?url={public_url}/live-post"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(embed.status(), StatusCode::OK);
    let embed = body_string(embed).await;
    assert!(embed.contains("\"title\":\"Live Post\""));

    let missing = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/oembed?url={public_url}/hidden-draft"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    assert_eq!(db::schema_phase(&pool).await.unwrap(), "40");
    let _ = std::fs::remove_dir_all(dir);
}
