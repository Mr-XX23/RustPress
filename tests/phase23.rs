use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, router};
use tower::ServiceExt;

const WXR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:wp="http://wordpress.org/export/1.2/">
<channel>
<title>Imported Site</title>
<wp:author>
<wp:author_id>2</wp:author_id>
<wp:author_login><![CDATA[pat]]></wp:author_login>
<wp:author_email><![CDATA[pat@example.com]]></wp:author_email>
<wp:author_display_name><![CDATA[Pat]]></wp:author_display_name>
</wp:author>
<wp:category>
<wp:category_nicename><![CDATA[news]]></wp:category_nicename>
<wp:cat_name><![CDATA[News]]></wp:cat_name>
</wp:category>
<item>
<title><![CDATA[Imported Hello]]></title>
<dc:creator><![CDATA[pat]]></dc:creator>
<content:encoded><![CDATA[<p>Imported body</p>]]></content:encoded>
<wp:post_name><![CDATA[imported-hello]]></wp:post_name>
<wp:status><![CDATA[publish]]></wp:status>
<wp:post_type><![CDATA[post]]></wp:post_type>
<category domain="category" nicename="news"><![CDATA[News]]></category>
</item>
<item>
<title><![CDATA[Imported Page]]></title>
<dc:creator><![CDATA[pat]]></dc:creator>
<content:encoded><![CDATA[Page body]]></content:encoded>
<wp:post_name><![CDATA[imported-page]]></wp:post_name>
<wp:status><![CDATA[publish]]></wp:status>
<wp:post_type><![CDATA[page]]></wp:post_type>
</item>
</channel>
</rss>
"#;

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase23-{nanos}"))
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

fn multipart(csrf: &str, xml: &str) -> (String, Vec<u8>) {
    let boundary = "rustpressboundary";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{csrf}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"site.wxr\"\r\n\
         Content-Type: text/xml\r\n\r\n{xml}\r\n--{boundary}--\r\n"
    );
    (
        format!("multipart/form-data; boundary={boundary}"),
        body.into_bytes(),
    )
}

#[tokio::test]
async fn wxr_import_and_export_round_trip_content() {
    let dir = temp_data_dir();
    let state = build_state(Config::for_test(dir.clone())).await.unwrap();
    let pool = state.pool.clone();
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
    let (ctype, body) = multipart(&csrf, WXR);
    let imported = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/import")
                .header(header::CONTENT_TYPE, ctype)
                .header(header::COOKIE, &cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(imported.status(), StatusCode::OK);
    let notice = body_string(imported).await;
    assert!(notice.contains("Imported 1 users, 1 posts, 1 pages"));

    let public = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/imported-hello")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(public.contains("Imported Hello"));
    assert!(public.contains("Imported body"));
    assert!(public.contains("News"));

    let page = body_string(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/imported-page")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(page.contains("Imported Page"));

    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE login = 'pat'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!hash.starts_with("$P$"));
    assert!(!hash.contains("wordpress"));
    let pat_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("login=pat&password=$P$Bwordpresshash"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pat_login.status(), StatusCode::OK);

    let export = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin/export")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(export.status(), StatusCode::OK);
    let wxr = body_string(export).await;
    assert!(wxr.contains("Imported Hello"));
    assert!(wxr.contains("wp:author_login"));
    assert!(!wxr.contains("password"));

    let _ = std::fs::remove_dir_all(dir);
}
