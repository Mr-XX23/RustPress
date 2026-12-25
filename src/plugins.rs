use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use wasmtime::{Config, Engine, Module, Store};

use crate::auth;
use crate::content;
use crate::db::Pool;
use crate::error::AppError;
use crate::hooks::Event;
use crate::settings;

pub const MAX_PLUGIN_BYTES: usize = 2 * 1024 * 1024;
const PLUGIN_FUEL: u64 = 50_000;
const MAX_EDITOR_HTML: usize = 64 * 1024;
pub const EDITOR_BODY_TOKEN: &str = "RUSTPRESS_EDITOR_BODY";

#[derive(Clone, Debug)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub wasm_path: String,
    pub enabled: bool,
    pub installed_at: String,
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::new();
        config.consume_fuel(true);
        config.wasm_backtrace(false);
        Engine::new(&config).expect("wasm engine")
    })
}

pub fn plugins_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins")
}

pub async fn list(pool: &Pool) -> Result<Vec<Plugin>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, String, i64, String)>(
        "SELECT id, name, version, wasm_path, enabled, installed_at FROM plugins ORDER BY name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, version, wasm_path, enabled, installed_at)| Plugin {
                id,
                name,
                version,
                wasm_path,
                enabled: enabled != 0,
                installed_at,
            },
        )
        .collect())
}

pub async fn install(
    pool: &Pool,
    data_dir: &Path,
    id: &str,
    name: &str,
    version: &str,
    wasm_bytes: &[u8],
) -> Result<(), AppError> {
    let id = plugin_id(id)?;
    let name = name.trim();
    let version = version.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::Invalid("Enter a plugin name.".into()));
    }
    if version.is_empty() || version.len() > 40 {
        return Err(AppError::Invalid("Enter a version.".into()));
    }
    if wasm_bytes.len() > MAX_PLUGIN_BYTES {
        return Err(AppError::Invalid("That WASM file is too large.".into()));
    }
    validate_wasm(wasm_bytes)?;
    let rel = format!("plugins/{id}/plugin.wasm");
    let disk = data_dir.join(&rel);
    if let Some(parent) = disk.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&disk, wasm_bytes).await?;
    let installed_at = auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO plugins (id, name, version, wasm_path, enabled, installed_at)
         VALUES ($1, $2, $3, $4, 1, $5)",
    )
    .bind(&id)
    .bind(name)
    .bind(version)
    .bind(&rel)
    .bind(&installed_at)
    .execute(pool)
    .await
    .map_err(|err| map_unique(err, "That plugin id is already installed."))?;
    Ok(())
}

pub async fn set_enabled(pool: &Pool, id: &str, enabled: bool) -> Result<(), AppError> {
    let updated = sqlx::query("UPDATE plugins SET enabled = $1 WHERE id = $2")
        .bind(if enabled { 1 } else { 0 })
        .bind(id)
        .execute(pool)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::Invalid("Missing plugin.".into()));
    }
    Ok(())
}

pub async fn active_editor(
    pool: &Pool,
    data_dir: &Path,
    body_markdown: &str,
) -> Result<Option<String>, AppError> {
    for plugin in list_enabled(pool).await? {
        let path = data_dir.join(&plugin.wasm_path);
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin wasm missing");
                continue;
            }
        };
        let body = body_markdown.to_string();
        let result = tokio::task::spawn_blocking(move || editor_html(&bytes, &body)).await;
        match result {
            Ok(Ok(Some(html))) => return Ok(Some(html)),
            Ok(Ok(None)) => {}
            Ok(Err(err)) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin editor failed");
            }
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin editor task failed");
            }
        }
    }
    Ok(None)
}

pub async fn run_event(pool: &Pool, data_dir: &Path, event: Event) -> Result<(), AppError> {
    if event != Event::Publish {
        return Ok(());
    }
    let hook = event.name();
    let plugins = list_enabled(pool).await?;
    for plugin in plugins {
        let path = data_dir.join(&plugin.wasm_path);
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin wasm missing");
                continue;
            }
        };
        let hook_name = hook.to_string();
        let result = tokio::task::spawn_blocking(move || invoke(&bytes, &hook_name)).await;
        match result {
            Ok(Ok(())) => {
                bump_publish_runs(pool).await?;
            }
            Ok(Err(err)) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin trap");
            }
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin task failed");
            }
        }
    }
    Ok(())
}

async fn bump_publish_runs(pool: &Pool) -> Result<(), AppError> {
    let now = auth::now_rfc3339()?;
    settings::put_raw(pool, "plugin_last_publish", &now).await?;
    let raw = settings::get_raw(pool, "plugin_publish_runs").await?;
    let current = raw.parse::<i64>().unwrap_or(0);
    settings::put_raw(pool, "plugin_publish_runs", &(current + 1).to_string()).await
}

async fn list_enabled(pool: &Pool) -> Result<Vec<Plugin>, AppError> {
    Ok(list(pool)
        .await?
        .into_iter()
        .filter(|plugin| plugin.enabled)
        .collect())
}

fn validate_wasm(bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() < 8 || &bytes[0..4] != b"\0asm" {
        return Err(AppError::Invalid("Upload a WASM module.".into()));
    }
    Module::validate(engine(), bytes)
        .map_err(|err| AppError::Invalid(format!("Invalid WASM module: {err}")))
}

fn editor_html(bytes: &[u8], body_markdown: &str) -> Result<Option<String>, AppError> {
    let module = Module::new(engine(), bytes)
        .map_err(|err| AppError::Invalid(format!("WASM load failed: {err}")))?;
    let mut store = Store::new(engine(), ());
    store
        .set_fuel(PLUGIN_FUEL)
        .map_err(|err| AppError::Invalid(format!("Fuel: {err}")))?;
    let instance = wasmtime::Instance::new(&mut store, &module, &[])
        .map_err(|err| AppError::Invalid(format!("WASM instantiate failed: {err}")))?;
    let Ok(func) = instance.get_typed_func::<(), (i32, i32)>(&mut store, "editor_html") else {
        return Ok(None);
    };
    let (ptr, len) = func
        .call(&mut store, ())
        .map_err(|err| AppError::Invalid(format!("WASM trap: {err}")))?;
    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or_else(|| AppError::Invalid("Editor plugin must export memory.".into()))?;
    let start =
        usize::try_from(ptr).map_err(|_| AppError::Invalid("Bad editor pointer.".into()))?;
    let len = usize::try_from(len).map_err(|_| AppError::Invalid("Bad editor length.".into()))?;
    if len == 0 || len > MAX_EDITOR_HTML {
        return Err(AppError::Invalid("Editor HTML is too large.".into()));
    }
    let end = start
        .checked_add(len)
        .ok_or_else(|| AppError::Invalid("Bad editor length.".into()))?;
    let data = memory.data(&store);
    let slice = data
        .get(start..end)
        .ok_or_else(|| AppError::Invalid("Editor HTML is outside plugin memory.".into()))?;
    let html = std::str::from_utf8(slice)
        .map_err(|_| AppError::Invalid("Editor HTML must be UTF-8.".into()))?;
    let cleaned = crate::render::clean_editor_html(html);
    Ok(Some(
        cleaned.replace(EDITOR_BODY_TOKEN, &escape_html(body_markdown)),
    ))
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn invoke(bytes: &[u8], export: &str) -> Result<(), AppError> {
    let module = Module::new(engine(), bytes)
        .map_err(|err| AppError::Invalid(format!("WASM load failed: {err}")))?;
    let mut store = Store::new(engine(), ());
    store
        .set_fuel(PLUGIN_FUEL)
        .map_err(|err| AppError::Invalid(format!("Fuel: {err}")))?;
    let instance = wasmtime::Instance::new(&mut store, &module, &[])
        .map_err(|err| AppError::Invalid(format!("WASM instantiate failed: {err}")))?;
    let func = instance
        .get_func(&mut store, export)
        .ok_or_else(|| AppError::Invalid(format!("WASM export {export} missing")))?;
    func.call(&mut store, &[], &mut [])
        .map_err(|err| AppError::Invalid(format!("WASM trap: {err}")))?;
    Ok(())
}

fn map_unique(err: sqlx::Error, message: &str) -> AppError {
    if crate::db::unique_violation(&err) {
        AppError::Invalid(message.into())
    } else {
        err.into()
    }
}

fn plugin_id(input: &str) -> Result<String, AppError> {
    let slug = content::slugify(input);
    if slug.is_empty() || slug.len() > 40 {
        return Err(AppError::Invalid("Choose a valid plugin id.".into()));
    }
    Ok(slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wasm_magic() {
        assert!(validate_wasm(b"not wasm").is_err());
    }
}
