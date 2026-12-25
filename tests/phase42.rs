use std::fs;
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
    std::env::temp_dir().join(format!("rustpress-phase42-{nanos}-{n}"))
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

async fn get_html(app: &axum::Router, uri: &str) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    (status, body_string(response).await)
}

fn write_theme_file(dir: &std::path::Path, name: &str, marker: &str) {
    fs::write(
        dir.join(name),
        format!("<!DOCTYPE html><html lang=\"en\"><body><p>{marker}</p><h1>{{{{ site_title if site_title else title }}}}</h1></body></html>"),
    )
    .unwrap();
}

#[tokio::test]
async fn switching_theme_changes_public_templates_and_falls_back() {
    let dir = temp_data_dir();
    let themes = dir.join("themes");
    fs::create_dir_all(themes.join("default")).unwrap();
    fs::create_dir_all(themes.join("ink")).unwrap();
    fs::write(themes.join("default").join("style.css"), "/* default */").unwrap();
    fs::write(themes.join("ink").join("style.css"), "/* ink */").unwrap();
    write_theme_file(&themes.join("ink"), "home.html", "INK-HOME");
    write_theme_file(&themes.join("ink"), "single.html", "INK-SINGLE");
    write_theme_file(&themes.join("ink"), "page.html", "INK-PAGE");
    write_theme_file(&themes.join("ink"), "archive.html", "INK-ARCHIVE");
    write_theme_file(&themes.join("ink"), "404.html", "INK-404");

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

    for (path, title, slug, extra) in [
        (
            "/admin/posts",
            "Hello",
            "hello-world",
            "&categories=News&status=published",
        ),
        ("/admin/pages", "About", "about", "&status=published"),
    ] {
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(path)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&title={title}&slug={slug}&body_markdown=Body{extra}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::SEE_OTHER);
    }

    let (_, home) = get_html(&app, "/").await;
    assert!(!home.contains("INK-HOME"));
    assert!(home.contains("Hello"));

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

    assert!(get_html(&app, "/").await.1.contains("INK-HOME"));
    assert!(
        get_html(&app, "/hello-world")
            .await
            .1
            .contains("INK-SINGLE")
    );
    assert!(get_html(&app, "/about").await.1.contains("INK-PAGE"));
    assert!(
        get_html(&app, "/category/news")
            .await
            .1
            .contains("INK-ARCHIVE")
    );
    let missing = get_html(&app, "/no-such-page").await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    assert!(missing.1.contains("INK-404"));

    fs::remove_file(themes.join("ink").join("404.html")).unwrap();
    let fallback = get_html(&app, "/no-such-page").await;
    assert_eq!(fallback.0, StatusCode::NOT_FOUND);
    assert!(!fallback.1.contains("INK-404"));
    assert!(fallback.1.contains("That address is not on this site."));
    assert!(get_html(&app, "/").await.1.contains("INK-HOME"));

    let _ = fs::remove_dir_all(dir);
}
