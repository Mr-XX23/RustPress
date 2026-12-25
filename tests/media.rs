use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tower::ServiceExt;

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x08, 0x06, 0x00, 0x00, 0x00, 0xC4, 0x0F, 0xBE,
    0x8B, 0x00, 0x00, 0x00, 0x12, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x98, 0x65, 0x22, 0xF4,
    0x1F, 0x1F, 0x66, 0x18, 0x19, 0x0A, 0x00, 0xA1, 0xFB, 0x77, 0xC1, 0x60, 0x1F, 0x67, 0x33, 0x00,
    0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase5-{nanos}"))
}

async fn body_bytes(response: axum::http::Response<Body>) -> Vec<u8> {
    response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

async fn body_string(response: axum::http::Response<Body>) -> String {
    String::from_utf8(body_bytes(response).await).unwrap()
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

fn multipart(
    csrf: &str,
    alt: &str,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> (String, Vec<u8>) {
    let boundary = "rustpressboundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{csrf}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"alt\"\r\n\r\n{alt}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n\
             Content-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

#[tokio::test]
async fn uploaded_image_shows_on_post_and_exe_is_rejected() {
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

    let (ctype, body) = multipart(&csrf, "A tiny dot", "dot.png", "image/png", PNG);
    let uploaded = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/media")
                .header(header::CONTENT_TYPE, ctype)
                .header(header::COOKIE, &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(uploaded.status(), StatusCode::SEE_OTHER);

    let png_library = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/media")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let before_open = png_library.split(">Open file</a>").next().unwrap();
    let url = before_open
        .rsplit("href=\"")
        .next()
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    assert!(url.starts_with("/uploads/"));
    assert!(!url.ends_with("-thumb.jpg"));
    assert!(png_library.contains("-thumb.jpg"));

    for (name, mime, bytes) in [
        (
            "dot.jpg",
            "image/jpeg",
            &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10][..],
        ),
        ("dot.gif", "image/gif", b"GIF89a......".as_slice()),
        (
            "dot.webp",
            "image/webp",
            b"RIFF\x10\x00\x00\x00WEBPVP8 ".as_slice(),
        ),
    ] {
        let (ctype, body) = multipart(&csrf, name, name, mime, bytes);
        let extra = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/media")
                    .header(header::CONTENT_TYPE, ctype)
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(extra.status(), StatusCode::SEE_OTHER, "{name}");
    }

    let library = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/media")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(library.contains("dot.png"));
    assert!(library.contains("dot.jpg"));
    assert!(library.contains("dot.gif"));
    assert!(library.contains("dot.webp"));
    assert!(library.contains("A tiny dot"));

    let file = app
        .clone()
        .oneshot(Request::builder().uri(&url).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(file.status(), StatusCode::OK);
    assert_eq!(
        file.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    assert_eq!(body_bytes(file).await, PNG);

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=With+Image&slug=with-image&body_markdown=%21%5BDot%5D%28{}%29&status=published",
                    url.replace('/', "%2F")
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let single = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/with-image")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(single.contains(&format!("src=\"{url}\"")));
    assert!(single.contains("alt=\"Dot\""));

    let (ctype, body) = multipart(
        &csrf,
        "",
        "tool.exe",
        "application/octet-stream",
        b"MZ fake executable",
    );
    let exe = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/media")
                .header(header::CONTENT_TYPE, ctype)
                .header(header::COOKIE, &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exe.status(), StatusCode::OK);
    let exe_html = body_string(exe).await;
    assert!(exe_html.contains("not allowed") || exe_html.contains("JPEG, PNG, GIF, WebP"));
    assert!(!exe_html.contains("tool.exe"));

    let (ctype, body) = multipart(&csrf, "", "fake.png", "image/png", b"not-an-image");
    let fake = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/media")
                .header(header::CONTENT_TYPE, ctype)
                .header(header::COOKIE, &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fake.status(), StatusCode::OK);
    assert!(body_string(fake).await.contains("JPEG, PNG, GIF, WebP"));

    let _ = std::fs::remove_dir_all(dir);
}
