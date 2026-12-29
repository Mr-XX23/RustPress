use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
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
    std::env::temp_dir().join(format!("rustpress-batch3-{nanos}-{n}"))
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

fn basic_auth(login: &str, secret: &str) -> String {
    let raw = format!("{login}:{secret}");
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(raw)
    )
}

#[tokio::test]
async fn batch3_wp_json_crud_wasm_hooks_filters_and_customizer() {
    let dir = temp_data_dir();
    let mut cfg = Config::for_test(dir.clone());
    cfg.themes_dir = std::path::PathBuf::from("themes");
    let state = build_state(cfg).await.unwrap();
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

    let admin_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE login = 'admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let secret = rustpress::app_passwords::create(&pool, admin_id, "wp-client")
        .await
        .unwrap();
    let auth = basic_auth("admin", &secret);

    // 1. Discovery roots (/wp-json and /wp-json/wp/v2)
    let root_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(root_res.status(), StatusCode::OK);
    let root_json: serde_json::Value = serde_json::from_str(&body_string(root_res).await).unwrap();
    assert_eq!(root_json["namespaces"][0], "wp/v2");

    let v2_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json/wp/v2")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(v2_res.status(), StatusCode::OK);

    // 2. Full /wp-json/wp/v2/posts CRUD + pagination headers (X-WP-Total / X-WP-TotalPages)
    let mut created_ids = Vec::new();
    for title in ["Alpha Post", "Beta Post", "Gamma Post"] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/wp-json/wp/v2/posts")
                    .header(header::AUTHORIZATION, &auth)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "title": title,
                            "content": format!("Body of {title}"),
                            "status": "publish"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let item: serde_json::Value = serde_json::from_str(&body_string(res).await).unwrap();
        created_ids.push(item["id"].as_i64().unwrap());
    }

    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json/wp/v2/posts?per_page=2&page=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    assert_eq!(list_res.headers().get("x-wp-total").unwrap(), "3");
    assert_eq!(list_res.headers().get("x-wp-totalpages").unwrap(), "2");
    let page1: Vec<serde_json::Value> = serde_json::from_str(&body_string(list_res).await).unwrap();
    assert_eq!(page1.len(), 2);

    // Update post via PUT
    let upd_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/wp-json/wp/v2/posts/{}", created_ids[0]))
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "title": "Alpha Updated" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upd_res.status(), StatusCode::OK);
    assert!(body_string(upd_res).await.contains("Alpha Updated"));

    // Force delete post via DELETE ?force=true
    let del_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!(
                    "/wp-json/wp/v2/posts/{}?force=true",
                    created_ids[2]
                ))
                .header(header::AUTHORIZATION, &auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_res.status(), StatusCode::OK);
    assert!(body_string(del_res).await.contains("\"deleted\":true"));

    // 3. Categories, Comments, Users/me, Types, Taxonomies, Settings, Search via /wp-json/wp/v2
    let cat_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/categories")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "name": "WP API" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cat_res.status(), StatusCode::CREATED);
    let cat_val: serde_json::Value = serde_json::from_str(&body_string(cat_res).await).unwrap();
    let cat_id = cat_val["id"].as_i64().unwrap();
    let del_cat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/wp-json/wp/v2/categories/{cat_id}"))
                .header(header::AUTHORIZATION, &auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_cat.status(), StatusCode::OK);

    let comment_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/comments")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "post": created_ids[0],
                        "content": "Comment from WP REST"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(comment_res.status(), StatusCode::CREATED);

    let me_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json/wp/v2/users/me")
                .header(header::AUTHORIZATION, &auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);
    assert!(body_string(me_res).await.contains("\"slug\":\"admin\""));

    let settings_upd = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/settings")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "title": "RustPress REST", "posts_per_page": 12 })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(settings_upd.status(), StatusCode::OK);
    assert!(body_string(settings_upd).await.contains("RustPress REST"));

    let search_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/wp-json/wp/v2/search?search=Alpha")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_res.status(), StatusCode::OK);
    assert!(body_string(search_res).await.contains("Alpha Updated"));

    // 3b. ?_embed=1 inlining + ?categories= & ?tags= ID filtering
    rustpress::content::replace_terms_for(&pool, created_ids[0], "category", "Rust")
        .await
        .unwrap();
    rustpress::content::replace_terms_for(&pool, created_ids[0], "tag", "Wasm")
        .await
        .unwrap();
    let rust_cat_id: i64 =
        sqlx::query_scalar("SELECT id FROM terms WHERE taxonomy = 'category' AND slug = 'rust'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let wasm_tag_id: i64 =
        sqlx::query_scalar("SELECT id FROM terms WHERE taxonomy = 'tag' AND slug = 'wasm'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let filtered_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/wp-json/wp/v2/posts?categories={rust_cat_id}&tags={wasm_tag_id}&_embed=1"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(filtered_res.status(), StatusCode::OK);
    assert_eq!(filtered_res.headers().get("x-wp-total").unwrap(), "1");
    let embedded_list: Vec<serde_json::Value> =
        serde_json::from_str(&body_string(filtered_res).await).unwrap();
    assert_eq!(embedded_list.len(), 1);
    assert_eq!(embedded_list[0]["_embedded"]["author"][0]["slug"], "admin");
    assert_eq!(
        embedded_list[0]["_embedded"]["wp:term"][0][0]["slug"],
        "rust"
    );
    assert_eq!(
        embedded_list[0]["_embedded"]["wp:term"][1][0]["slug"],
        "wasm"
    );

    // 4. WASM Action (with payload) + Filter (filter_content, sanitized against XSS) + Uninstall
    let wat_src = r#"
    (module
      (memory (export "memory") 1)
      (data (i32.const 1024) "<p>Filtered by WASM</p><script>alert(1)</script>")
      (func (export "alloc") (param i32) (result i32)
        i32.const 2048
      )
      (func (export "on_publish") (param i32 i32))
      (func (export "filter_content") (param i32 i32) (result i32 i32)
        i32.const 1024
        i32.const 48
      )
    )
    "#;
    let wasm_bytes = wat::parse_str(wat_src).unwrap();
    rustpress::plugins::install(
        &pool,
        &dir,
        "filter-demo",
        "Filter Demo",
        "1.0.0",
        &wasm_bytes,
    )
    .await
    .unwrap();

    // Publish triggers on_publish(ptr, len) with JSON payload
    let pub_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/wp-json/wp/v2/posts")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "title": "Hooked Post",
                        "slug": "hooked-post",
                        "content": "Original body",
                        "status": "publish"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_res.status(), StatusCode::CREATED);
    let last_payload = rustpress::settings::get_raw(&pool, "plugin_last_payload")
        .await
        .unwrap();
    assert!(last_payload.contains("hooked-post"));

    // Public render runs filter_content and strips <script>
    let filtered_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/hooked-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(filtered_html.contains("Filtered by WASM"));
    assert!(!filtered_html.contains("<script>alert(1)</script>"));

    // Uninstall plugin via admin route
    let uninstall_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/plugins/filter-demo/delete")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("csrf_token={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(uninstall_res.status(), StatusCode::OK);
    let after_uninstall = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/hooked-post")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(after_uninstall.contains("Original body"));

    // 5. Theme metadata + Theme Customizer reflected on /theme.css
    let themes_html = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/themes")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(themes_html.contains("Editorial typography theme"));

    let cust_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/themes/customize")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "csrf_token={csrf}&accent_color=%232563eb&font_family=serif&max_width=72rem&custom_css=.hero+%7B+padding%3A+2rem%3B+%7D"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_res.status(), StatusCode::OK);

    let theme_css = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/theme.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(theme_css.contains("--accent: #2563eb;"));
    assert!(theme_css.contains("Georgia"));
    assert!(theme_css.contains("max-inline-size: 72rem;"));
    assert!(theme_css.contains(".hero { padding: 2rem; }"));

    let _ = std::fs::remove_dir_all(dir);
}
