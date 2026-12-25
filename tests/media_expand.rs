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
    std::env::temp_dir().join(format!("rustpress-phase13-{nanos}"))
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

fn multipart(csrf: &str, filename: &str, content_type: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = "rustpressboundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{csrf}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"alt\"\r\n\r\nPhase 13\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n\
             Content-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn upload(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> axum::http::Response<Body> {
    let (ctype, body) = multipart(csrf, filename, content_type, bytes);
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/media")
                .header(header::CONTENT_TYPE, ctype)
                .header(header::COOKIE, cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn variants_and_extra_types_use_the_same_upload_path() {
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

    let png = upload(&app, &cookie, &csrf, "dot.png", "image/png", PNG).await;
    assert_eq!(png.status(), StatusCode::SEE_OTHER);
    let pdf = upload(
        &app,
        &cookie,
        &csrf,
        "notes.pdf",
        "application/pdf",
        b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n",
    )
    .await;
    assert_eq!(pdf.status(), StatusCode::SEE_OTHER);
    let mp3 = upload(
        &app,
        &cookie,
        &csrf,
        "tone.mp3",
        "audio/mpeg",
        b"ID3phase13",
    )
    .await;
    assert_eq!(mp3.status(), StatusCode::SEE_OTHER);
    let mp4 = upload(
        &app,
        &cookie,
        &csrf,
        "clip.mp4",
        "video/mp4",
        b"\x00\x00\x00\x18ftypisom",
    )
    .await;
    assert_eq!(mp4.status(), StatusCode::SEE_OTHER);

    let fake = upload(
        &app,
        &cookie,
        &csrf,
        "notes.pdf",
        "application/pdf",
        b"not-a-pdf",
    )
    .await;
    assert_eq!(fake.status(), StatusCode::OK);
    assert!(body_string(fake).await.contains("PDF"));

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
    assert!(library.contains("notes.pdf"));
    assert!(library.contains("tone.mp3"));
    assert!(library.contains("clip.mp4"));
    assert!(library.contains("[Phase 13]("));
    let thumb = library
        .split("src=\"")
        .filter_map(|part| part.split('"').next())
        .find(|src| src.ends_with("-thumb.jpg"))
        .unwrap()
        .to_string();

    let thumb_file = app
        .clone()
        .oneshot(Request::builder().uri(&thumb).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(thumb_file.status(), StatusCode::OK);
    assert_eq!(
        thumb_file.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/jpeg"
    );
    assert!(!body_bytes(thumb_file).await.is_empty());

    let pdf_url = library
        .split("href=\"")
        .filter_map(|part| part.split('"').next())
        .find(|href| href.starts_with("/uploads/") && href.ends_with(".pdf"))
        .unwrap()
        .to_string();
    let pdf_file = app
        .oneshot(
            Request::builder()
                .uri(&pdf_url)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pdf_file.status(), StatusCode::OK);
    assert_eq!(
        pdf_file.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/pdf"
    );

    let _ = std::fs::remove_dir_all(dir);
}
