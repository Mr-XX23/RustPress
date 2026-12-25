use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::db;
use rustpress::{build_state, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase40-{nanos}"))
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

fn cookies_from(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .collect::<Vec<_>>()
        .join("; ")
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

async fn setup_login(app: &axum::Router) -> (String, String) {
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
    let csrf = csrf_from_admin(app, &cookie).await;
    (cookie, csrf)
}

async fn publish(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    title: &str,
    slug: &str,
    extra: &str,
) {
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title={title}&slug={slug}&body_markdown=Body+{slug}&status=published{extra}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
}

fn utc_ymd() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        / 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}/{month:02}/{day:02}")
}

#[tokio::test]
async fn sticky_password_comments_and_permalinks_work() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "40");
    let app = router(state);
    let (cookie, csrf) = setup_login(&app).await;

    publish(&app, &cookie, &csrf, "Older", "older-post", "").await;
    publish(&app, &cookie, &csrf, "Pinned", "pinned-post", "&sticky=1").await;

    let home = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    let pinned_at = home.find("Pinned").unwrap();
    let older_at = home.find("Older").unwrap();
    assert!(pinned_at < older_at);

    publish(
        &app,
        &cookie,
        &csrf,
        "Secret",
        "secret-post",
        "&post_password=open-sesame",
    )
    .await;
    let locked = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/secret-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(locked.contains("This post is password protected."));
    assert!(!locked.contains("Body secret-post"));
    let api = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/posts")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(api.contains("\"title\":\"Secret\"") || api.contains("\"title\": \"Secret\""));
    assert!(!api.contains("Body secret-post"));
    let feed = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/feed").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(feed.contains("This post is password protected."));
    assert!(!feed.contains("Body secret-post"));
    let search = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/search?q=Secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(!search.contains("Body secret-post"));
    assert!(!search.contains("href=\"/secret-post\""));

    let unlocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/secret-post")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("password=open-sesame"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unlocked.status(), StatusCode::SEE_OTHER);
    let pass_cookie = cookies_from(&unlocked);
    let opened = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/secret-post")
                    .header(header::COOKIE, pass_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(opened.contains("Body secret-post"));

    publish(
        &app,
        &cookie,
        &csrf,
        "Quiet",
        "quiet-post",
        "&comments_closed=1",
    )
    .await;
    let quiet = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/quiet-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(!quiet.contains("Leave a comment"));
    let blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/quiet-post/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "author_name=Pat&author_email=pat@example.com&body=Hello",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::NOT_FOUND);

    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=RustPress&site_tagline=Notes&permalink_style=date"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::OK);

    let date_path = format!("/{}/older-post", utc_ymd());
    let dated = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&date_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dated.status(), StatusCode::OK);
    assert!(body_string(dated).await.contains("Body older-post"));

    let home = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(home.contains(&format!("href=\"{date_path}\"")));
}
