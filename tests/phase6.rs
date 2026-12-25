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
    std::env::temp_dir().join(format!("rustpress-phase6-{nanos}"))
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
async fn pending_comment_stays_hidden_until_approved_and_author_cannot_edit_others() {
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

    let admin_cookie = login(&app, "admin", "password1").await;
    let admin_csrf = csrf_from_admin(&app, &admin_cookie).await;

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(format!(
                    "csrf_token={admin_csrf}&title=Admin+Post&slug=admin-post&body_markdown=Admin+body&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let posts = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/posts")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let admin_post_id = posts
        .split(">Admin Post</th>")
        .nth(1)
        .unwrap()
        .split("/admin/posts/")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();

    let comment = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin-post/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "author_name=Visitor&author_email=visitor@example.com&body=Please+publish+me",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(comment.status(), StatusCode::SEE_OTHER);

    let public_before = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(!public_before.contains("Please publish me"));
    assert!(!public_before.contains("visitor@example.com"));

    let queue = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/comments")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(queue.contains("Please publish me"));
    let comment_id = queue
        .split("/admin/comments/")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_string();

    let approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/comments/{comment_id}/approve"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(format!("csrf_token={admin_csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve.status(), StatusCode::SEE_OTHER);

    let public_after = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(public_after.contains("Please publish me"));
    assert!(!public_after.contains("visitor@example.com"));

    let author = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/users")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(format!(
                    "csrf_token={admin_csrf}&login=writer&email=writer@example.com&password=password1&role=author"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(author.status(), StatusCode::SEE_OTHER);

    let editor = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/users")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(format!(
                    "csrf_token={admin_csrf}&login=editor&email=editor@example.com&password=password1&role=editor"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(editor.status(), StatusCode::SEE_OTHER);

    let users = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/users")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(users.contains("writer"));
    assert!(users.contains("editor"));

    let writer_cookie = login(&app, "writer", "password1").await;
    let writer_csrf = csrf_from_admin(&app, &writer_cookie).await;
    let own = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &writer_cookie)
                .body(Body::from(format!(
                    "csrf_token={writer_csrf}&title=Writer+Post&slug=writer-post&body_markdown=Mine&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(own.status(), StatusCode::SEE_OTHER);

    let forbidden_edit = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/posts/{admin_post_id}"))
                .header(header::COOKIE, &writer_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_edit.status(), StatusCode::FORBIDDEN);

    let forbidden_save = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{admin_post_id}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &writer_cookie)
                .body(Body::from(format!(
                    "csrf_token={writer_csrf}&title=Hacked&slug=admin-post&body_markdown=Nope&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_save.status(), StatusCode::FORBIDDEN);

    let still = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(still.contains("Admin body"));
    assert!(!still.contains("Nope"));

    let spam = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin-post/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "author_name=Spammer&author_email=spam@example.com&body=Buy+now",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spam.status(), StatusCode::SEE_OTHER);
    let queue = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/comments")
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let spam_id = queue
        .split("Buy now")
        .nth(1)
        .unwrap()
        .split("/admin/comments/")
        .nth(1)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_string();
    let marked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/comments/{spam_id}/spam"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(format!("csrf_token={admin_csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(marked.status(), StatusCode::SEE_OTHER);
    let public_spam = body_string(
        app.oneshot(
            Request::builder()
                .uri("/admin-post")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert!(!public_spam.contains("Buy now"));

    let _ = std::fs::remove_dir_all(dir);
}
