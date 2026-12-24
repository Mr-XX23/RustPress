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
    let app = router(state);

    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("listening on http://{bind}");
    axum::serve(listener, app).await?;
    Ok(())
}
