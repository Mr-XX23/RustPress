use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tower::ServiceExt;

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

fn verify_token_from(mail: &str) -> String {
    mail.replace("=\r\n", "")
        .replace("=\n", "")
        .replace("=3D", "=")
        .split("token=")
        .nth(1)
        .unwrap()
        .chars()
        .take(64)
        .collect()
}

fn temp_data_dir() -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rustpress-batch2-{nanos}-{n}"))
}

async fn body_string(response: axum::http::Response<Body>) -> String {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn cookie_from(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|value| {
            let raw = value.to_str().ok()?;
            if raw.starts_with("rustpress_session=") && !raw.starts_with("rustpress_session=;") {
                Some(raw.split(';').next()?.to_string())
            } else {
                None
            }
        })
        .expect("session cookie")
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
async fn batch2_seo_archives_nested_menus_profile_reassign_and_discussion() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let app = router(state);

    // Setup & login as admin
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

    // 1. Default robots.txt allows crawling and lists sitemap
    let robots_default = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/robots.txt")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(robots_default.contains("Sitemap: http://127.0.0.1:8080/sitemap.xml"));

    // 2. Profile update: change display name
    let prof = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/profile")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&display_name=Ada+Lovelace&email=admin@example.com"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prof.status(), StatusCode::OK);

    // 3. Publish a post and verify canonical + OG tags + author & date archives
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Launch+Note&slug=launch-note&body_markdown=Hello+world&excerpt=Short+SEO+summary&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let single_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/launch-note")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(single_html.contains("rel=\"canonical\" href=\"http://127.0.0.1:8080/launch-note\""));
    assert!(single_html.contains("property=\"og:title\" content=\"Launch Note\""));
    assert!(single_html.contains("content=\"Short SEO summary\""));
    assert!(single_html.contains("Ada Lovelace"));

    // Author archive
    let author_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/author/admin")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(author_html.contains("Author: Ada Lovelace"));
    assert!(author_html.contains("Launch Note"));

    // Date archive (year and year/month from published_at)
    let published_at: String =
        sqlx::query_scalar("SELECT published_at FROM posts WHERE slug = 'launch-note'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let year = &published_at[0..4];
    let month = &published_at[5..7];
    let year_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/{year}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(year_html.contains(&format!("Archive: {year}")));
    assert!(year_html.contains("Launch Note"));

    let month_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/{year}/{month}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(month_html.contains(&format!("Archive: {year}-{month}")));

    // 4. Nested primary menu + footer menu
    let add_parent = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/menus")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=primary&label=Docs&url=/docs"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_parent.status(), StatusCode::SEE_OTHER);
    let parent_id: i64 = sqlx::query_scalar("SELECT id FROM menu_items WHERE label = 'Docs'")
        .fetch_one(&pool)
        .await
        .unwrap();

    let add_child = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/menus")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=primary&label=API&url=/api&parent_id={parent_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_child.status(), StatusCode::SEE_OTHER);
    let child_id: i64 = sqlx::query_scalar("SELECT id FROM menu_items WHERE label = 'API'")
        .fetch_one(&pool)
        .await
        .unwrap();

    // 3rd-level nested menu item (Docs -> API -> Auth)
    let add_grandchild = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/menus")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=primary&label=Auth&url=/api/auth&parent_id={child_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_grandchild.status(), StatusCode::SEE_OTHER);

    let add_footer = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/menus")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=footer&label=Privacy&url=/privacy"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_footer.status(), StatusCode::SEE_OTHER);

    let home_html = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(home_html.contains("class=\"submenu\""));
    assert!(home_html.contains("API"));
    assert!(home_html.contains("Auth"));
    assert!(home_html.contains("class=\"footer-nav\""));
    assert!(home_html.contains("Privacy"));

    // 4b. Registration is closed by default (404), then works when enabled in settings
    let reg_closed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/register")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_closed.status(), StatusCode::NOT_FOUND);

    // 5. Discussion + Membership settings (auto-approve + open registration as contributor) & discourage search engines
    let save_disc = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=RustPress&site_tagline=Tag&locale=en&permalink_style=slug&reading_present=1&discourage_search_engines=1&comments_enabled=1&comments_auto_approve=1&registration_enabled=1&default_role=contributor"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_disc.status(), StatusCode::OK);

    let reg_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/register")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "login=newbie&email=newbie@example.com&password=password1",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_ok.status(), StatusCode::SEE_OTHER);
    let newbie = rustpress::users::find_account_by_login(&pool, "newbie")
        .await
        .unwrap()
        .expect("registered user");
    assert_eq!(newbie.role, "contributor");

    let robots_blocked = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/robots.txt")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(robots_blocked.contains("Disallow: /"));

    let comment_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/launch-note/comment")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "author_name=Sam&author_email=sam@example.com&body=Great+post",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(comment_res.status(), StatusCode::SEE_OTHER);

    let comment_id: i64 = sqlx::query_scalar(
        "SELECT id FROM comments WHERE author_name = 'Sam' AND status = 'approved'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let reply_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/comments/{comment_id}/reply"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}&body=Thanks+Sam")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reply_res.status(), StatusCode::SEE_OTHER);
    let post_after = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/launch-note")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(post_after.contains("Thanks Sam"));
    assert!(post_after.contains("content=\"noindex, nofollow\""));

    // 6. Create second user owning a post, then delete with content reassignment to admin
    let author_id = rustpress::users::create_account(
        &pool,
        "writer",
        "writer@example.com",
        "password1",
        "author",
    )
    .await
    .unwrap();
    let admin_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE login = 'admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let post_id = rustpress::content::save(
        &pool,
        &dir,
        rustpress::content::SaveInput {
            existing_id: None,
            author_id,
            post_type: "post",
            title: "Writer Post",
            slug_input: "writer-post",
            body_markdown: "Written by writer",
            excerpt_input: "",
            status: "published",
            scheduled_at: "",
            categories: "",
            tags: "",
            featured_media_id: None,
            parent_id: None,
            menu_order: 0,
            sticky: false,
            comments_open: true,
            password: None,
        },
    )
    .await
    .unwrap();

    // Deleting without reassign_to shows error banner instead of silently ignoring
    let del_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/users/{author_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}&reassign_to=0")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_blocked.status(), StatusCode::OK);
    let del_blocked_html = body_string(del_blocked).await;
    assert!(del_blocked_html.contains("role=\"alert\""));
    assert!(del_blocked_html.contains("reassign"));

    let del_user = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/users/{author_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&reassign_to={admin_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_user.status(), StatusCode::SEE_OTHER);
    let new_owner: i64 = sqlx::query_scalar("SELECT author_id FROM posts WHERE id = $1")
        .bind(post_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(new_owner, admin_id);
    assert!(
        rustpress::users::find_account(&pool, author_id)
            .await
            .unwrap()
            .is_none()
    );

    // 7. Email verification when SMTP is configured
    let inbox = Arc::new(Mutex::new(Vec::new()));
    let smtp_port = smtp_mock(inbox.clone()).await;
    let save_smtp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=RustPress&site_tagline=Tag&locale=en&permalink_style=slug&reading_present=1&registration_enabled=1&default_role=subscriber&smtp_host=127.0.0.1&smtp_port={smtp_port}&smtp_from=noreply@example.com"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_smtp.status(), StatusCode::OK);

    let reg_pending = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/register")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "login=verifieduser&email=verified@example.com&password=password1",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_pending.status(), StatusCode::OK);
    assert!(body_string(reg_pending).await.contains("Check your email"));
    assert!(
        rustpress::users::find_account_by_login(&pool, "verifieduser")
            .await
            .unwrap()
            .is_none()
    );

    let mail = inbox.lock().unwrap().first().cloned().expect("verify mail");
    let token = verify_token_from(&mail);
    let verify_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/register/verify?token={token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_ok.status(), StatusCode::SEE_OTHER);
    assert!(
        rustpress::users::find_account_by_login(&pool, "verifieduser")
            .await
            .unwrap()
            .is_some()
    );
    let verify_reuse = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/register/verify?token={token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(verify_reuse.contains("invalid or has expired"));

    let _ = std::fs::remove_dir_all(dir);
}
