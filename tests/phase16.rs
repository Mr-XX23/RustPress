use std::fs;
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
    std::env::temp_dir().join(format!("rustpress-phase16-{nanos}"))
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
async fn switching_theme_changes_public_css_and_falls_back() {
    let dir = temp_data_dir();
    let themes = dir.join("themes");
    fs::create_dir_all(themes.join("default")).unwrap();
    fs::create_dir_all(themes.join("ink")).unwrap();
    fs::write(
        themes.join("default").join("style.css"),
        "/* default-theme */",
    )
    .unwrap();
    fs::write(themes.join("ink").join("style.css"), "/* ink-theme */").unwrap();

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

    let home = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(home.contains("/theme.css"));

    let css = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/theme.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(css.contains("default-theme"));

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

    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/themes")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}&theme=ink")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::OK);
    assert!(body_string(saved).await.contains("Theme saved."));

    let css = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/theme.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(css.contains("ink-theme"));

    sqlx::query("UPDATE settings SET value = 'missing' WHERE key = 'active_theme'")
        .execute(&pool)
        .await
        .unwrap();
    let css = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/theme.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(css.contains("default-theme"));

    let _ = fs::remove_dir_all(dir);
}
