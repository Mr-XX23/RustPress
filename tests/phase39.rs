use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::db;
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
    std::env::temp_dir().join(format!("rustpress-phase39-{nanos}"))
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

async fn get_html(app: &axum::Router, uri: &str, cookie: Option<&str>) -> String {
    let mut builder = Request::builder().uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    body_string(
        app.clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await
}

fn option_id(html: &str, label: &str) -> String {
    let needle = format!(">{label}</option>");
    html.split(&needle)
        .next()
        .unwrap()
        .rsplit("value=\"")
        .next()
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string()
}

fn numbered_ids(html: &str, prefix: &str) -> Vec<String> {
    html.split(prefix)
        .skip(1)
        .filter_map(|part| {
            let id = part.split('"').next().unwrap_or("");
            id.chars()
                .all(|c| c.is_ascii_digit())
                .then(|| id.to_string())
        })
        .collect()
}

#[tokio::test]
async fn featured_image_and_page_tree_work() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "40");
    let app = router(state);
    let (cookie, csrf) = setup_login(&app).await;

    let (ctype, body) = multipart(&csrf, "Hero dot", "hero.png", "image/png", PNG);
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

    let (ctype, body) = multipart(
        &csrf,
        "Brief",
        "brief.pdf",
        "application/pdf",
        b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n",
    );
    let pdf = app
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
    assert_eq!(pdf.status(), StatusCode::SEE_OTHER);

    let editor = get_html(&app, "/admin/posts/new", Some(&cookie)).await;
    assert!(editor.contains("Featured image"));
    let featured = editor
        .split("name=\"featured_media_id\"")
        .nth(1)
        .unwrap()
        .split("</select>")
        .next()
        .unwrap();
    assert!(featured.contains("hero.png"));
    assert!(!featured.contains("brief.pdf"));
    let media_id = option_id(&editor, "hero.png");
    let pdf_id = media_id.parse::<i64>().unwrap() + 1;

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Hero+Post&slug=hero-post&body_markdown=Shown&status=published&featured_media_id={media_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let public = get_html(&app, "/hero-post", None).await;
    assert!(public.contains("class=\"featured-image\""));
    assert!(public.contains("/uploads/"));
    assert!(public.contains("alt=\"Hero dot\""));

    let rejected = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/posts")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&title=Bad+Hero&slug=bad-hero&body_markdown=No&status=draft&featured_media_id={pdf_id}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(rejected.contains("Featured image must be an image."));

    let parent = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Parent+Page&slug=parent-page&body_markdown=Parent&status=published&menu_order=1"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(parent.status(), StatusCode::SEE_OTHER);

    let pages = get_html(&app, "/admin/pages", Some(&cookie)).await;
    let parent_id = numbered_ids(&pages, "/admin/pages/")
        .into_iter()
        .next()
        .unwrap();

    let child = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Child+Page&slug=child-page&body_markdown=Child&status=published&parent_id={parent_id}&menu_order=2&featured_media_id={media_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(child.status(), StatusCode::SEE_OTHER);

    let tree = get_html(&app, "/admin/pages", Some(&cookie)).await;
    assert!(tree.contains("Parent"));
    assert!(tree.contains("Order"));
    assert!(tree.contains("Parent Page"));
    let child_row = tree.split(">Child Page</th>").nth(1).unwrap();
    assert!(child_row.contains("Parent Page"));
    assert!(child_row.contains(">2</td>"));

    let child_public = get_html(&app, "/child-page", None).await;
    assert!(child_public.contains("class=\"featured-image\""));

    let pages = get_html(&app, "/admin/pages", Some(&cookie)).await;
    let ids = numbered_ids(&pages, "/admin/pages/");
    let child_id = ids.into_iter().find(|id| id != &parent_id).unwrap();
    let looped = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/admin/pages/{parent_id}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&title=Parent+Page&slug=parent-page&body_markdown=Parent&status=published&parent_id={child_id}&menu_order=1"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(looped.contains("That parent would make a loop."));
}
