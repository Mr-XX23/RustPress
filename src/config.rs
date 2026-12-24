use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub database: PathBuf,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        let data_dir = PathBuf::from(env_or("RUSTPRESS_DATA", "./data"));
        let database = env::var("RUSTPRESS_DATABASE")
            .ok()
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("rustpress.db"));
        let bind = env_or("RUSTPRESS_BIND", "127.0.0.1:8080")
            .parse()
            .map_err(|e| AppError::Config(format!("RUSTPRESS_BIND: {e}")))?;

        Ok(Self {
            bind,
            data_dir,
            database,
        })
    }

    pub fn for_test(data_dir: PathBuf) -> Self {
        let database = data_dir.join("rustpress.db");
        Self {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            data_dir,
            database,
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}
