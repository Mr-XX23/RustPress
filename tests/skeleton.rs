use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rustpress::config::Config;
use rustpress::{build_state, db, router};
use tower::ServiceExt;

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("rustpress-phase1-{nanos}"))
}

#[tokio::test]
async fn sqlite_migrates_and_home_returns_page() {
    let dir = temp_data_dir();
    let config = Config::for_test(dir.clone());
    let db_path = config.database.clone();

    let state = build_state(config).await.expect("db and migrations");
    assert!(db::db_file_exists(&db_path));
    assert_eq!(db::schema_phase(&state.pool).await.unwrap(), "1");

    let app = router(state);
    let response = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("RustPress"));
    assert!(body.contains("Schema phase: 1"));

    let _ = std::fs::remove_dir_all(dir);
}
