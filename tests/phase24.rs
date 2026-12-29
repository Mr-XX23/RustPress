use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, db, router};
use tower::ServiceExt;

fn postgres_url() -> String {
    std::env::var("RUSTPRESS_TEST_POSTGRES")
        .unwrap_or_else(|_| "postgres://rustpress:rustpress@127.0.0.1:5432/rustpress".into())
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
async fn postgres_runs_setup_and_publishes_a_post() {
    let url = postgres_url();
    sqlx::any::install_default_drivers();
    let reset = match sqlx::AnyPool::connect(&url).await {
        Ok(pool) => pool,
        Err(err) => {
            eprintln!("skipping Postgres test: {err}");
            return;
        }
    };
    sqlx::query("DROP SCHEMA public CASCADE")
        .execute(&reset)
        .await
        .unwrap();
    sqlx::query("CREATE SCHEMA public")
        .execute(&reset)
        .await
        .unwrap();
    reset.close().await;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("rustpress-phase24-{nanos}"));
    let mut config = Config::for_test(dir.clone());
    config.postgres_url = Some(url);
    let state = build_state(config).await.unwrap();
    let pool = state.pool.clone();
    assert_eq!(db::schema_phase(&pool).await.unwrap(), "42");
    assert!(db::is_postgres());
    let app = router(state);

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
    let cookie = cookie_from(&login);
    let csrf = csrf_from_admin(&app, &cookie).await;
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Postgres+Post&slug=postgres-post&body_markdown=Hello&status=published&scheduled_at=&categories=&tags="
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::SEE_OTHER);

    let public = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/postgres-post")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(public.status(), StatusCode::OK);
    assert!(body_string(public).await.contains("Postgres Post"));

    let search = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/search?q=Postgres")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(search.contains("Postgres Post"));

    // Verify Batch 1 & Batch 2 Postgres queries (pagination, terms CRUD, robots, author archive)
    let page1 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/page/1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page1.status(), StatusCode::OK);
    let author = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/author/admin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(author.status(), StatusCode::OK);
    let robots = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/robots.txt")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(robots.status(), StatusCode::OK);
    let cat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/categories")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&name=PgCat&slug=pgcat"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cat.status(), StatusCode::SEE_OTHER);

    // Trash + permanent delete on Postgres
    let draft = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/posts")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Temp+Pg&slug=temp-pg&body_markdown=Bye&status=draft"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(draft.status(), StatusCode::SEE_OTHER);
    let draft_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'temp-pg'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let trash = app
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
    assert_eq!(trash.status(), StatusCode::SEE_OTHER);
    let del = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{draft_id}/delete"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del.status(), StatusCode::SEE_OTHER);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE id = $1")
        .bind(draft_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    // Multi-location footer menu + date archive on Postgres
    let footer = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/menus")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&location=footer&label=PgFooter&url=/pg"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(footer.status(), StatusCode::SEE_OTHER);
    let published_at: String =
        sqlx::query_scalar("SELECT published_at FROM posts WHERE slug = 'postgres-post'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let date_arch = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/{}/{}", &published_at[0..4], &published_at[5..7]))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(date_arch.status(), StatusCode::OK);

    // Batch 3 checks on live Postgres (/wp-json/wp/v2 pagination headers + theme customizer)
    let wp_posts = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json/wp/v2/posts?per_page=5&page=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wp_posts.status(), StatusCode::OK);
    assert_eq!(wp_posts.headers().get("x-wp-total").unwrap(), "1");

    let customizer = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/themes/customize")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&accent_color=%232563eb&font_family=sans"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(customizer.status(), StatusCode::OK);

    // Batch 4 checks on live Postgres (ETag/304, /admin/health, Quick Edit, Autosave, /admin/activity)
    let first = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/postgres-post")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let etag = first
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let cached = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/postgres-post")
                .header(header::IF_NONE_MATCH, &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);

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
    let health_html = body_string(health).await;
    assert!(health_html.contains("PostgreSQL"));
    assert!(health_html.contains("schema phase 42"));

    let post_id: i64 = sqlx::query_scalar("SELECT id FROM posts WHERE slug = 'postgres-post'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let qe = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{post_id}/quick-edit"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Postgres+Quick&slug=postgres-post&status=published"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(qe.status(), StatusCode::SEE_OTHER);

    let auto = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/admin/posts/{post_id}/autosave"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&title=Draft+Title&body_markdown=WIP&excerpt="
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auto.status(), StatusCode::OK);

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
    assert!(act_html.contains("post.quick_edit"));
    assert!(act_html.contains("theme.customize"));

    let _ = std::fs::remove_dir_all(dir);
}
