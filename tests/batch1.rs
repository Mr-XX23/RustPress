use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rustpress-batch1-{nanos}-{n}"))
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
async fn batch1_reading_pagination_excerpt_trash_terms_and_media() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
    let app = router(state);

    // Setup & login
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

    // 1. Create 3 published posts (one with custom excerpt)
    for (i, title) in ["First Post", "Second Post", "Third Post"]
        .iter()
        .enumerate()
    {
        let excerpt = if i == 2 { "Custom+manual+summary" } else { "" };
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/posts")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&title={}&slug=&body_markdown=Body+{i}&excerpt={excerpt}&status=published&categories=News&tags=",
                        title.replace(' ', "+")
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
    }

    // 2. Create static Home and Blog pages
    for (title, slug, body) in [
        ("Welcome Home", "welcome-home", "Static+front+page+content"),
        ("Blog", "blog", "Blog+intro"),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/pages")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(format!(
                        "csrf_token={csrf}&title={}&slug={slug}&body_markdown={body}&status=published",
                        title.replace(' ', "+")
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
    }
    let home_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'welcome-home'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let blog_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'blog'")
        .fetch_one(&pool)
        .await
        .unwrap();

    // 3. Configure Reading settings: posts_per_page=2, static front page, blog posts page
    let save_settings = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/settings")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&site_title=RustPress&site_tagline=Tagline&locale=en&permalink_style=slug&posts_per_page=2&front_page_id={home_id}&posts_page_id={blog_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(save_settings.status(), StatusCode::OK);

    // Home renders static front page
    let home_html = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(home_html.contains("Static front page content"));

    // /blog renders page 1 (2 posts + manual excerpt + Next link to /blog/page/2)
    let blog_p1 = body_string(
        app.clone()
            .oneshot(Request::builder().uri("/blog").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(blog_p1.contains("Custom manual summary"));
    assert!(blog_p1.contains("/blog/page/2"));

    // /blog/page/2 renders remaining post + Previous link to /blog
    let blog_p2 = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/blog/page/2")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(blog_p2.contains("Page 2 of 2"));
    assert!(blog_p2.contains("href=\"/blog\""));

    // Category pagination works too
    let cat_p2 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/category/news/page/2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cat_p2.status(), StatusCode::OK);

    // 4. Trash and permanently delete First Post
    let first_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'first-post'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let trash_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{first_id}/trash"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trash_res.status(), StatusCode::SEE_OTHER);

    let del_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{first_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_res.status(), StatusCode::SEE_OTHER);
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE id = $1")
        .bind(first_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);

    // 5. Categories CRUD
    let create_cat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/categories")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&name=Tutorials&slug=tutorials"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_cat.status(), StatusCode::SEE_OTHER);
    let cat_id: i64 = sqlx::query_scalar(
        "SELECT id FROM terms WHERE taxonomy = 'category' AND slug = 'tutorials'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let update_cat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/categories/{cat_id}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&name=Guides&slug=guides"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_cat.status(), StatusCode::SEE_OTHER);
    let cat_name: String = sqlx::query_scalar("SELECT name FROM terms WHERE id = $1")
        .bind(cat_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cat_name, "Guides");
    let delete_cat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/categories/{cat_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(delete_cat.status(), StatusCode::SEE_OTHER);

    // 6. Media update & delete
    let png_bytes: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
        0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77, 0x53, 0xDE,
    ];
    let admin_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE login = 'admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let stored = rustpress::media::store(&pool, &dir, admin_id, "hero.png", "Old alt", png_bytes)
        .await
        .unwrap();
    let media_disk = rustpress::media::disk_path(&dir, &stored.rel_path).unwrap();
    assert!(media_disk.exists());

    let upd_media = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/media/{}", stored.id))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&original_name=banner.png&alt=Updated+alt"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upd_media.status(), StatusCode::SEE_OTHER);
    let updated = rustpress::media::find_by_id(&pool, stored.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.original_name, "banner.png");
    assert_eq!(updated.alt, "Updated alt");

    let del_media = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/media/{}/delete", stored.id))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_media.status(), StatusCode::SEE_OTHER);
    assert!(
        rustpress::media::find_by_id(&pool, stored.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(!media_disk.exists());

    let _ = std::fs::remove_dir_all(dir);
}
