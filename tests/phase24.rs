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
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "40");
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
        app.oneshot(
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

    let _ = std::fs::remove_dir_all(dir);
}
