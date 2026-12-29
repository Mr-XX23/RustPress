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
    std::env::temp_dir().join(format!("rustpress-phase48-{nanos}-{n}"))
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

async fn save_item(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    path: &str,
    title: &str,
    slug: &str,
    status: &str,
) {
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title={title}&slug={slug}&body_markdown=Body+of+{slug}&status={status}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
}

async fn get_html(app: &axum::Router, cookie: Option<&str>, uri: &str) -> (StatusCode, String) {
    let mut builder = Request::builder().uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    (status, body_string(response).await)
}

fn first_id(html: &str, prefix: &str) -> String {
    html.split(prefix)
        .skip(1)
        .find_map(|part| {
            let id = part.split(['/', '"']).next()?;
            if !id.is_empty() && id.chars().all(|ch| ch.is_ascii_digit()) {
                Some(id.to_string())
            } else {
                None
            }
        })
        .expect("numeric id")
}

fn id_for_title(html: &str, title: &str, kind: &str) -> String {
    let marker = format!(">{title}</th>");
    let rest = html
        .split(&marker)
        .nth(1)
        .unwrap_or_else(|| panic!("missing {title}"));
    first_id(rest, &format!("href=\"/admin/{kind}/"))
}

#[tokio::test]
async fn trash_restore_and_draft_preview_stay_off_the_public_site() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "42");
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
    let cookie = login(&app, "admin", "password1").await;
    let csrf = csrf_from_admin(&app, &cookie).await;

    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Secret Draft",
        "secret-draft",
        "draft",
    )
    .await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Live Note",
        "live-note",
        "published",
    )
    .await;
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/pages",
        "About Draft",
        "about-draft",
        "draft",
    )
    .await;

    let (public_draft, _) = get_html(&app, None, "/secret-draft").await;
    assert_eq!(public_draft, StatusCode::NOT_FOUND);

    let drafts = get_html(&app, Some(&cookie), "/admin/posts?status=draft")
        .await
        .1;
    assert!(drafts.contains("Preview"));
    let draft_id = id_for_title(&drafts, "Secret Draft", "posts");

    let guest_preview = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/posts/{draft_id}/preview"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guest_preview.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        guest_preview.headers().get(header::LOCATION).unwrap(),
        "/admin/login"
    );

    let preview = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/admin/posts/{draft_id}/preview"))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview.status(), StatusCode::OK);
    assert_eq!(
        preview.headers().get("x-robots-tag").unwrap(),
        "noindex, nofollow"
    );
    let preview_html = body_string(preview).await;
    assert!(preview_html.contains("Secret Draft"));
    assert!(preview_html.contains("Preview. Visitors cannot see this page."));
    assert!(preview_html.contains("Body of secret-draft"));

    let pages = get_html(&app, Some(&cookie), "/admin/pages?status=draft")
        .await
        .1;
    let page_id = id_for_title(&pages, "About Draft", "pages");
    let page_preview = get_html(
        &app,
        Some(&cookie),
        &format!("/admin/pages/{page_id}/preview"),
    )
    .await;
    assert_eq!(page_preview.0, StatusCode::OK);
    assert!(page_preview.1.contains("About Draft"));

    let published = get_html(&app, Some(&cookie), "/admin/posts?status=published")
        .await
        .1;
    let live_id = id_for_title(&published, "Live Note", "posts");
    let trashed = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{live_id}/trash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trashed.status(), StatusCode::SEE_OTHER);
    let (gone, _) = get_html(&app, None, "/live-note").await;
    assert_eq!(gone, StatusCode::NOT_FOUND);

    let trash = get_html(&app, Some(&cookie), "/admin/posts?status=trash")
        .await
        .1;
    assert!(trash.contains("Live Note"));
    assert!(trash.contains("Restore"));
    assert!(trash.contains("Restore selected"));

    let restored = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{live_id}/untrash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restored.status(), StatusCode::SEE_OTHER);
    let live = get_html(&app, None, "/live-note").await;
    assert_eq!(live.0, StatusCode::OK);
    assert!(live.1.contains("Live Note"));

    let trash_draft = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{draft_id}/trash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trash_draft.status(), StatusCode::SEE_OTHER);
    let restore_draft = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{draft_id}/untrash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restore_draft.status(), StatusCode::SEE_OTHER);
    let drafts_again = get_html(&app, Some(&cookie), "/admin/posts?status=draft")
        .await
        .1;
    assert!(drafts_again.contains("Secret Draft"));
    let (still_hidden, _) = get_html(&app, None, "/secret-draft").await;
    assert_eq!(still_hidden, StatusCode::NOT_FOUND);

    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "Old Slug",
        "shared-slug",
        "published",
    )
    .await;
    let old_list = get_html(&app, Some(&cookie), "/admin/posts?status=published")
        .await
        .1;
    let old_id = id_for_title(&old_list, "Old Slug", "posts");
    let trash_old = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{old_id}/trash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trash_old.status(), StatusCode::SEE_OTHER);
    save_item(
        &app,
        &cookie,
        &csrf,
        "/admin/posts",
        "New Slug",
        "shared-slug",
        "published",
    )
    .await;
    let restore_old = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{old_id}/untrash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restore_old.status(), StatusCode::SEE_OTHER);
    let restored_old = get_html(&app, None, "/shared-slug-2").await;
    assert_eq!(restored_old.0, StatusCode::OK);
    assert!(restored_old.1.contains("Old Slug"));
    let kept = get_html(&app, None, "/shared-slug").await;
    assert_eq!(kept.0, StatusCode::OK);
    assert!(kept.1.contains("New Slug"));

    let trash_page = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages/bulk")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&status=draft&action=trash&ids={page_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trash_page.status(), StatusCode::SEE_OTHER);
    let restore_page = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/pages/bulk")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&status=trash&action=restore&ids={page_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restore_page.status(), StatusCode::SEE_OTHER);
    let pages_again = get_html(&app, Some(&cookie), "/admin/pages?status=draft")
        .await
        .1;
    assert!(pages_again.contains("About Draft"));
}
