use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::AppError;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn staged_binary(data_dir: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "rustpress.exe"
    } else {
        "rustpress"
    };
    data_dir.join("updates").join(name)
}

pub fn check_update(update_url: &str) -> Result<String, AppError> {
    let url = update_url.trim();
    if url.is_empty() {
        return Ok(String::new());
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(AppError::Invalid(
            "Update URL must be http or https.".into(),
        ));
    }
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "15", url])
        .output()
        .map_err(|_| AppError::Invalid("curl is required to check for updates.".into()))?;
    if !output.status.success() {
        return Err(AppError::Invalid("Update check failed.".into()));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    parse_latest_version(&body)
        .ok_or_else(|| AppError::Invalid("Update feed had no version.".into()))
}

pub fn download_update(update_url: &str, dest: &Path) -> Result<(), AppError> {
    let url = artifact_url(update_url)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let status = Command::new("curl")
        .args(["-fL", "--max-time", "120", "-o"])
        .arg(dest)
        .arg(&url)
        .status()
        .map_err(|_| AppError::Invalid("curl is required to download updates.".into()))?;
    if !status.success() {
        return Err(AppError::Invalid("Update download failed.".into()));
    }
    Ok(())
}

fn artifact_url(update_url: &str) -> Result<String, AppError> {
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "15", update_url.trim()])
        .output()
        .map_err(|_| AppError::Invalid("curl is required to download updates.".into()))?;
    if !output.status.success() {
        return Err(AppError::Invalid("Update feed failed.".into()));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    let key = if cfg!(windows) { "windows" } else { "linux" };
    for line in body.lines() {
        let line = line.trim();
        if let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            return Ok(value.trim().to_string());
        }
    }
    Err(AppError::Invalid(
        "Update feed is missing a windows= or linux= binary URL.".into(),
    ))
}

fn parse_latest_version(body: &str) -> Option<String> {
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((name, value)) = line.split_once('=')
            && name.trim() == "version"
        {
            return Some(value.trim().to_string());
        }
        if !line.contains('=') {
            return Some(line.to_string());
        }
    }
    None
}

pub fn newer_than_current(latest: &str) -> bool {
    !latest.is_empty() && latest != VERSION
}
