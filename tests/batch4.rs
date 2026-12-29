use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tower::ServiceExt;

async fn test_app(name: &str) -> (axum::Router, std::path::PathBuf, rustpress::db::Pool) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("rustpress-batch4-{name}-{nanos}"));
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    (router(state), dir, pool)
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

async fn setup_and_login(app: &axum::Router) -> (String, String) {
    let setup = app
        .clone()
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
    assert_eq!(setup.status(), StatusCode::SEE_OTHER);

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
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let cookie = cookie_from(&login);

    let admin = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let html = body_string(admin).await;
    let csrf = html
        .split("name=\"csrf_token\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    (cookie, csrf)
}

async fn start_mock_smtp() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let received: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let store = received.clone();
    tokio::spawn(async move {
        if let Ok((stream, _)) = listener.accept().await {
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let _ = write_half.write_all(b"220 localhost ESMTP\r\n").await;
            let mut line = String::new();
            let mut in_data = false;
            let mut data = String::new();
            while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                if in_data {
                    if line == ".\r\n" || line == ".\n" {
                        in_data = false;
                        store.lock().unwrap().push(data.clone());
                        data.clear();
                        let _ = write_half.write_all(b"250 OK\r\n").await;
                    } else {
                        data.push_str(&line);
                    }
                } else {
                    let upper = line.to_ascii_uppercase();
                    if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                        let _ = write_half.write_all(b"250 localhost\r\n").await;
                    } else if upper.starts_with("MAIL") || upper.starts_with("RCPT") {
                        let _ = write_half.write_all(b"250 OK\r\n").await;
                    } else if upper.starts_with("DATA") {
                        in_data = true;
                        let _ = write_half
                            .write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n")
                            .await;
                    } else if upper.starts_with("QUIT") {
                        let _ = write_half.write_all(b"221 Bye\r\n").await;
                        break;
                    } else {
                        let _ = write_half.write_all(b"250 OK\r\n").await;
                    }
                }
                line.clear();
            }
        }
    });
    (port, received)
}

#[tokio::test]
async fn etag_and_cache_control_on_public_pages_and_uploads() {
    let (app, dir, pool) = test_app("cache").await;
    let (cookie, csrf) = setup_and_login(&app).await;

    // Create a published post
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Cache+Me&slug=cache-me&body_markdown=Hello+ETag&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    // Home and single post return ETag + Cache-Control and 304 on If-None-Match
    for uri in ["/", "/cache-me"] {
        let first = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        assert_eq!(
            first.headers().get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=0, must-revalidate"
        );
        let etag = first
            .headers()
            .get(header::ETAG)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        let second = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header(header::IF_NONE_MATCH, &etag)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(second.status(), StatusCode::NOT_MODIFIED);
        assert!(body_string(second).await.is_empty());
    }

    // Static assets expose Cache-Control
    let css = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/static/admin.css")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(css.status(), StatusCode::OK);
    assert_eq!(
        css.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=3600"
    );

    // Upload a valid 1x1 PNG and verify immutable cache headers + 304
    let png_bytes: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, b'I', b'H', b'D',
        b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, b'I', b'D', b'A', b'T', 0x78, 0x9c, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, b'I',
        b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,
    ];
    let boundary = "----rpbatch4";
    let mut multipart = Vec::new();
    multipart.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{csrf}\r\n"
        )
        .as_bytes(),
    );
    multipart.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"alt\"\r\n\r\npixel\r\n")
            .as_bytes(),
    );
    multipart.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"dot.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart.extend_from_slice(png_bytes);
    multipart.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let upload = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/media")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &cookie)
                .body(Body::from(multipart))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload.status(), StatusCode::SEE_OTHER);

    let media_items = rustpress::media::list(&pool).await.unwrap();
    let media_url = media_items[0].url();
    let media_first = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&media_url)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(media_first.status(), StatusCode::OK);
    assert_eq!(
        media_first.headers().get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=31536000, immutable"
    );
    let media_etag = media_first
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let media_304 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&media_url)
                .header(header::IF_NONE_MATCH, &media_etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(media_304.status(), StatusCode::NOT_MODIFIED);

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn site_health_smtp_test_mail_and_activity_log() {
    let (app, dir, _pool) = test_app("health").await;
    let (cookie, csrf) = setup_and_login(&app).await;

    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/health")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    let html = body_string(health).await;
    assert!(html.contains("Site Health"));
    assert!(html.contains("SQLite"));
    assert!(html.contains("schema phase 42"));
    assert!(html.contains("Not configured"));

    // Configure local mock SMTP server
    let (smtp_port, received) = start_mock_smtp().await;
    let save_settings = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=Ops+Blog&site_tagline=Fast&smtp_host=127.0.0.1&smtp_port={smtp_port}&smtp_from=noreply@example.com"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_settings.status(), StatusCode::OK);

    let test_mail = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/health/test-mail")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}&to=ops@example.com")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(test_mail.status(), StatusCode::OK);
    let mail_html = body_string(test_mail).await;
    assert!(mail_html.contains("Test email sent to ops@example.com."));
    assert!(mail_html.contains("Configured"));

    let messages = received.lock().unwrap();
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("RustPress SMTP test email"));
    drop(messages);

    // Activity Log captures login, settings.save, mail.test and supports ?q= filter
    let activity = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/activity")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(activity.status(), StatusCode::OK);
    let act_html = body_string(activity).await;
    assert!(act_html.contains("login"));
    assert!(act_html.contains("settings.save"));
    assert!(act_html.contains("mail.test"));
    assert!(act_html.contains("ops@example.com"));

    let filtered = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/activity?q=mail.test")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(filtered.status(), StatusCode::OK);
    let filtered_html = body_string(filtered).await;
    assert!(filtered_html.contains("mail.test"));
    assert!(!filtered_html.contains("settings.save"));

    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn quick_edit_and_autosave_lifecycle() {
    let (app, dir, pool) = test_app("editor").await;
    let (cookie, csrf) = setup_and_login(&app).await;

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Original+Post&slug=original-post&body_markdown=Keep+this+body+intact.&status=published&categories=News&tags=rust"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let post_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'original-post'")
        .fetch_one(&pool)
        .await
        .unwrap();

    // Quick Edit updates title, slug, and status while preserving body and terms
    let qe = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{post_id}/quick-edit"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Quick+Edited+Title&slug=quick-edited&status=draft"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qe.status(), StatusCode::SEE_OTHER);

    let post = rustpress::content::find_by_id(&pool, post_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(post.title, "Quick Edited Title");
    assert_eq!(post.slug, "quick-edited");
    assert_eq!(post.status, "draft");
    assert_eq!(post.body_markdown, "Keep this body intact.");
    let cats = rustpress::content::term_names(&pool, post_id, "category")
        .await
        .unwrap();
    assert_eq!(cats, "News");

    // Autosave stores a draft snapshot without overwriting the saved post
    let autosave = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{post_id}/autosave"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Autosaved+WIP+Title&body_markdown=Autosaved+WIP+Body&excerpt=WIP+excerpt"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(autosave.status(), StatusCode::OK);
    let autosave_json: serde_json::Value =
        serde_json::from_str(&body_string(autosave).await).unwrap();
    assert!(autosave_json["saved_at"].as_str().is_some());

    // Live DB row is unchanged
    let still = rustpress::content::find_by_id(&pool, post_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(still.title, "Quick Edited Title");
    assert_eq!(still.body_markdown, "Keep this body intact.");

    // Edit page offers the autosave restore banner
    let edit_page = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/posts/{post_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(edit_page.status(), StatusCode::OK);
    let edit_html = body_string(edit_page).await;
    assert!(edit_html.contains("data-restore-autosave"));
    assert!(edit_html.contains("Autosaved WIP Title"));
    assert!(edit_html.contains("Autosaved WIP Body"));

    // Manual save clears the autosave snapshot
    let saved = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{post_id}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Final+Title&slug=quick-edited&body_markdown=Final+body&status=published&categories=News&tags=rust"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::SEE_OTHER);

    let edit_after = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/posts/{post_id}"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let edit_after_html = body_string(edit_after).await;
    assert!(!edit_after_html.contains("data-restore-autosave"));

    // Activity Log includes post.quick_edit
    let activity = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/activity")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(body_string(activity).await.contains("post.quick_edit"));

    let _ = std::fs::remove_dir_all(dir);
}
