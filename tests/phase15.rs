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

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase15-{nanos}"))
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

async fn smtp_mock(inbox: Arc<Mutex<Vec<String>>>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                break;
            };
            let inbox = inbox.clone();
            tokio::spawn(async move {
                let (reader, mut writer) = socket.into_split();
                let mut reader = BufReader::new(reader);
                let _ = writer.write_all(b"220 rustpress-test\r\n").await;
                let mut line = String::new();
                let mut data = String::new();
                let mut in_data = false;
                loop {
                    line.clear();
                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        break;
                    }
                    if in_data {
                        if line == ".\r\n" {
                            in_data = false;
                            inbox.lock().unwrap().push(data.clone());
                            data.clear();
                            let _ = writer.write_all(b"250 queued\r\n").await;
                        } else {
                            data.push_str(&line);
                        }
                        continue;
                    }
                    let upper = line.to_ascii_uppercase();
                    if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                        let _ = writer.write_all(b"250 rustpress-test\r\n").await;
                    } else if upper.starts_with("MAIL") || upper.starts_with("RCPT") {
                        let _ = writer.write_all(b"250 ok\r\n").await;
                    } else if upper.starts_with("DATA") {
                        in_data = true;
                        let _ = writer.write_all(b"354 go\r\n").await;
                    } else if upper.starts_with("QUIT") {
                        let _ = writer.write_all(b"221 bye\r\n").await;
                        break;
                    } else {
                        let _ = writer.write_all(b"250 ok\r\n").await;
                    }
                }
            });
        }
    });
    port
}

fn decode_quoted_printable(input: &str) -> String {
    let unfolded = input.replace("=\r\n", "").replace("=\n", "");
    let bytes = unfolded.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn token_from(mail: &str) -> String {
    decode_quoted_printable(mail)
        .split("token=")
        .nth(1)
        .unwrap()
        .chars()
        .take(64)
        .collect()
}

#[tokio::test]
async fn password_reset_email_sets_a_new_password() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let app = router(state);
    let inbox = Arc::new(Mutex::new(Vec::new()));
    let port = smtp_mock(inbox.clone()).await;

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

    let login_page = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/login")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(login_page.contains("/admin/reset"));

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
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=RustPress&site_tagline=Notes&smtp_host=127.0.0.1&smtp_port={port}&smtp_from=noreply@example.com"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(saved.status(), StatusCode::OK);
    assert!(body_string(saved).await.contains("Settings saved."));

    let unknown = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/reset")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("email=missing@example.com"))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(unknown.contains("If that email is registered, a reset link is on its way."));
    assert!(inbox.lock().unwrap().is_empty());

    let requested = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/reset")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("email=admin@example.com"))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(requested.contains("If that email is registered, a reset link is on its way."));

    let mail = {
        let mut tries = 0;
        loop {
            if let Some(mail) = inbox.lock().unwrap().first().cloned() {
                break mail;
            }
            tries += 1;
            assert!(tries < 50, "reset mail did not arrive");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    assert!(decode_quoted_printable(&mail).contains("/admin/reset/confirm?token="));
    let token = token_from(&mail);
    assert_eq!(token.len(), 64);

    let stored: String = sqlx::query_scalar("SELECT token_hash FROM password_resets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(stored, token);
    assert_eq!(stored, rustpress::auth::hash_token(&token));

    let confirm = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/reset/confirm?token={token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm.status(), StatusCode::OK);
    assert!(body_string(confirm).await.contains("Choose a new password"));

    let reset = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/reset/confirm")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "token={token}&password=password2&password_confirm=password2"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset.status(), StatusCode::SEE_OTHER);

    let reused = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/admin/reset/confirm?token={token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(reused.contains("This reset link is invalid or has expired."));

    let old_login = app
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
    assert!(
        body_string(old_login)
            .await
            .contains("Invalid login or password.")
    );

    let new_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("login=admin&password=password2"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(new_login.status(), StatusCode::SEE_OTHER);

    inbox.lock().unwrap().clear();
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/reset")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("email=admin@example.com"))
                .unwrap(),
        )
        .await
        .unwrap();
    let mail = {
        let mut tries = 0;
        loop {
            if let Some(mail) = inbox.lock().unwrap().first().cloned() {
                break mail;
            }
            tries += 1;
            assert!(tries < 50, "second reset mail did not arrive");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    let token = token_from(&mail);
    sqlx::query(
        "UPDATE password_resets SET expires_at = '2000-01-01T00:00:00Z' WHERE used_at IS NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
    let expired = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/admin/reset/confirm?token={token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(expired.contains("This reset link is invalid or has expired."));

    let _ = std::fs::remove_dir_all(dir);
}
