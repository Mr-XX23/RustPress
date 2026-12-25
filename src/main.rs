use rustpress::config::Config;
use rustpress::{build_state, router};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), rustpress::error::AppError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let bind = config.bind;
    let state = build_state(config).await?;
    rustpress::hooks::register_core();
    rustpress::jobs::spawn(state.pool.clone(), state.data_dir.clone());
    let app = router(state);

    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("listening on http://{bind}");
    tracing::info!("logs go to stdout/stderr; set RUST_LOG to change verbosity");
    axum::serve(listener, app).await?;
    Ok(())
}
