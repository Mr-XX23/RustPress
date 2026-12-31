use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sqlx::any::AnyPoolOptions;

use crate::config::Config;
use crate::error::AppError;

pub type Pool = sqlx::AnyPool;

static POSTGRES: AtomicBool = AtomicBool::new(false);

pub fn is_postgres() -> bool {
    POSTGRES.load(Ordering::Relaxed)
}

pub fn unique_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db) => {
            let message = db.message();
            message.contains("UNIQUE") || message.contains("duplicate key")
        }
        _ => false,
    }
}

pub async fn connect(config: &Config) -> Result<Pool, AppError> {
    sqlx::any::install_default_drivers();
    tokio::fs::create_dir_all(&config.data_dir).await?;
    tokio::fs::create_dir_all(config.data_dir.join("uploads")).await?;

    let pool = if let Some(url) = &config.postgres_url {
        POSTGRES.store(true, Ordering::Relaxed);
        AnyPoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await?
    } else {
        POSTGRES.store(false, Ordering::Relaxed);
        if let Some(parent) = config.database.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        AnyPoolOptions::new()
            .max_connections(5)
            .connect(&sqlite_url(&config.database)?)
            .await?
    };

    if config.postgres_url.is_some() {
        sqlx::migrate!("./migrations_pg").run(&pool).await?;
    } else {
        sqlx::migrate!("./migrations").run(&pool).await?;
    }
    crate::visual::sync_plugin_meta(&pool).await?;
    Ok(pool)
}

pub async fn schema_phase(pool: &Pool) -> Result<String, AppError> {
    let value: String = sqlx::query_scalar("SELECT value FROM app_meta WHERE key = 'schema_phase'")
        .fetch_one(pool)
        .await?;
    Ok(value)
}

pub fn db_file_exists(path: &Path) -> bool {
    path.exists()
}

pub(crate) fn sqlite_url(path: &Path) -> Result<String, AppError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut encoded = String::new();
    for byte in absolute.to_string_lossy().replace('\\', "/").bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    // sqlite: keeps a Windows drive path intact; sqlite:// would treat C: as a host.
    Ok(format!("sqlite:{encoded}?mode=rwc"))
}
