use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rustpress::config::Config;
use rustpress::{build_state, db_migrate, router};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), rustpress::error::AppError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    rustpress::hooks::register_core();

    loop {
        let config = Config::from_env()?;
        let data_dir = config.data_dir.clone();
        let state = match build_state(config.clone()).await {
            Ok(state) => state,
            Err(err) => {
                if let Some(fallback_desc) = db_migrate::fallback_on_boot_failure(&data_dir) {
                    tracing::error!(
                        error = %err,
                        fallback = %fallback_desc,
                        "database connection failed on boot; reverting data/db.json to fallback database"
                    );
                    let fallback_cfg = Config::from_env()?;
                    build_state(fallback_cfg).await?
                } else {
                    return Err(err);
                }
            }
        };

        let bind = config.bind;
        let restart = state.restart.clone();
        let pool = state.pool.clone();
        let job_handle = rustpress::jobs::spawn(state.pool.clone(), state.data_dir.clone());
        let app = router(state);

        let listener = bind_with_retry(bind).await?;
        tracing::info!("listening on http://{bind}");
        tracing::info!("logs go to stdout/stderr; set RUST_LOG to change verbosity");

        let should_restart = Arc::new(AtomicBool::new(false));
        let restart_flag = should_restart.clone();
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                tokio::select! {
                    _ = restart.notified() => {
                        restart_flag.store(true, Ordering::SeqCst);
                    }
                    _ = tokio::signal::ctrl_c() => {}
                }
            })
            .await?;

        job_handle.abort();
        pool.close().await;

        if !should_restart.load(Ordering::SeqCst) {
            break;
        }
        tracing::info!("reloading RustPress engine with updated database configuration...");
    }

    Ok(())
}

async fn bind_with_retry(
    bind: std::net::SocketAddr,
) -> Result<tokio::net::TcpListener, std::io::Error> {
    let mut last_err = None;
    for attempt in 0..15 {
        match tokio::net::TcpListener::bind(bind).await {
            Ok(listener) => return Ok(listener),
            Err(err) => {
                last_err = Some(err);
                if attempt < 14 {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
    Err(last_err.expect("at least one bind attempt"))
}
