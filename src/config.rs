use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub database: PathBuf,
    pub postgres_url: Option<String>,
    pub cookie_secure: bool,
    pub public_url: String,
    pub themes_dir: PathBuf,
    pub update_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        let data_dir = PathBuf::from(env_or("RUSTPRESS_DATA", "./data"));
        let database_env = env::var("RUSTPRESS_DATABASE")
            .ok()
            .filter(|v| !v.is_empty());
        let postgres_url = database_env.as_ref().and_then(|value| {
            if value.starts_with("postgres://") || value.starts_with("postgresql://") {
                Some(value.clone())
            } else {
                None
            }
        });
        let database = match &database_env {
            Some(value) if postgres_url.is_none() => PathBuf::from(value),
            _ => data_dir.join("rustpress.db"),
        };
        let bind = env_or("RUSTPRESS_BIND", "127.0.0.1:8080")
            .parse()
            .map_err(|e| AppError::Config(format!("RUSTPRESS_BIND: {e}")))?;
        let public_url = env_or("RUSTPRESS_PUBLIC_URL", "http://127.0.0.1:8080")
            .trim_end_matches('/')
            .to_string();
        let cookie_secure = public_url.starts_with("https://");
        let themes_dir = PathBuf::from(env_or("RUSTPRESS_THEMES", "./themes"));
        let update_url = env::var("RUSTPRESS_UPDATE_URL").unwrap_or_default();

        Ok(Self {
            bind,
            data_dir,
            database,
            postgres_url,
            cookie_secure,
            public_url,
            themes_dir,
            update_url,
        })
    }

    pub fn for_test(data_dir: PathBuf) -> Self {
        let database = data_dir.join("rustpress.db");
        let themes_dir = data_dir.join("themes");
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            data_dir,
            database,
            postgres_url: None,
            cookie_secure: false,
            public_url: "http://127.0.0.1:8080".into(),
            themes_dir,
            update_url: String::new(),
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}
