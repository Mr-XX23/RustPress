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
    std::env::temp_dir().join(format!("rustpress-phase19-{nanos}"))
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

#[tokio::test]
async fn contributor_can_draft_but_not_publish() {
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

    let admin = login(&app, "admin", "password1").await;
    let csrf = csrf_from_admin(&app, &admin).await;
    for (login_name, email, role) in [
        ("contrib", "contrib@example.com", "contributor"),
        ("reader", "reader@example.com", "subscriber"),
    ] {
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/users")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &admin)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&login={login_name}&email={email}&password=password1&role={role}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::SEE_OTHER);
    }

    let contrib = login(&app, "contrib", "password1").await;
    let contrib_csrf = csrf_from_admin(&app, &contrib).await;
    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &contrib)
                .body(Body::from(format!(
                    "csrf_token={contrib_csrf}&title=Needs+Review&slug=needs-review&body_markdown=Draft&status=published&scheduled_at=&categories=&tags="
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::SEE_OTHER);

    let public = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/needs-review")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(public.status(), StatusCode::NOT_FOUND);

    let queue = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/posts")
                    .header(header::COOKIE, &admin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(queue.contains("pending"));

    let reader = login(&app, "reader", "password1").await;
    let denied = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/posts")
                .header(header::COOKIE, &reader)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    let _ = std::fs::remove_dir_all(dir);
}
