use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
    std::env::temp_dir().join(format!("rustpress-phase14-{nanos}"))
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

async fn approve_latest(app: &axum::Router, cookie: &str, csrf: &str, needle: &str) {
    let queue = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/comments")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let comment_id = queue
        .split(needle)
        .nth(1)
        .unwrap()
        .split("/admin/comments/")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    let approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/comments/{comment_id}/approve"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn replies_nest_and_failed_login_is_delayed() {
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

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Thread&slug=thread&body_markdown=Talk&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let parent = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/thread/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "author_name=Ada&author_email=ada@example.com&body=Top+level",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(parent.status(), StatusCode::SEE_OTHER);
    approve_latest(&app, &cookie, &csrf, "Top level").await;

    let public = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/thread")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let parent_id = public
        .split("?reply=")
        .nth(1)
        .unwrap()
        .split('#')
        .next()
        .unwrap()
        .to_string();

    let reply_form = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/thread?reply={parent_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(reply_form.contains("Replying to a comment."));
    assert!(reply_form.contains(&format!("name=\"parent_id\" value=\"{parent_id}\"")));

    let reply = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/thread/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "author_name=Ben&author_email=ben@example.com&body=A+reply&parent_id={parent_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::SEE_OTHER);

    let hidden = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/thread")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(hidden.contains("Top level"));
    assert!(!hidden.contains("A reply"));

    approve_latest(&app, &cookie, &csrf, "A reply").await;
    let threaded = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/thread")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(threaded.contains("Top level"));
    assert!(threaded.contains("A reply"));
    assert!(threaded.contains("comment-reply"));
    let top_at = threaded.find("Top level").unwrap();
    let reply_at = threaded.find("A reply").unwrap();
    assert!(top_at < reply_at);

    let started = Instant::now();
    let bad = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("login=admin&password=wrong-password"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::OK);
    assert!(started.elapsed().as_millis() >= 900);
    assert!(
        body_string(bad)
            .await
            .contains("Invalid login or password.")
    );

    let _ = std::fs::remove_dir_all(dir);
}
