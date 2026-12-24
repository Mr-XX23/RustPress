use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::config::Config;
use crate::error::AppError;

pub async fn connect(config: &Config) -> Result<SqlitePool, AppError> {
    if let Some(parent) = config.database.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::create_dir_all(&config.data_dir).await?;

    let options = SqliteConnectOptions::new()
        .filename(&config.database)
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub async fn schema_phase(pool: &SqlitePool) -> Result<String, AppError> {
    let value: String = sqlx::query_scalar("SELECT value FROM app_meta WHERE key = 'schema_phase'")
        .fetch_one(pool)
        .await?;
    Ok(value)
}

pub fn db_file_exists(path: &Path) -> bool {
    path.exists()
}
