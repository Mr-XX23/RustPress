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
const PLUGIN_FUEL: u64 = 100_000;
const MAX_EDITOR_HTML: usize = 64 * 1024;
const MAX_FILTER_BYTES: usize = 256 * 1024;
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

pub async fn uninstall(pool: &Pool, data_dir: &Path, id: &str) -> Result<(), AppError> {
    let Some(plugin) = list(pool).await?.into_iter().find(|p| p.id == id) else {
        return Err(AppError::Invalid("Missing plugin.".into()));
    };
    if plugin.wasm_path.is_empty() {
        return Err(AppError::Invalid(
            "Built-in plugins cannot be uninstalled; disable them instead.".into(),
        ));
    }
    sqlx::query("DELETE FROM plugins WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    let disk = data_dir.join(&plugin.wasm_path);
    let _ = tokio::fs::remove_file(&disk).await;
    if let Some(dir) = disk.parent() {
        let _ = tokio::fs::remove_dir(dir).await;
    }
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
        if plugin.wasm_path.is_empty() {
            continue;
        }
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
    run_event_with_payload(pool, data_dir, event, "{}").await
}

pub async fn run_event_with_payload(
    pool: &Pool,
    data_dir: &Path,
    event: Event,
    payload: &str,
) -> Result<(), AppError> {
    let hook = event.name();
    let plugins = list_enabled(pool).await?;
    for plugin in plugins {
        if plugin.wasm_path.is_empty() {
            continue;
        }
        let path = data_dir.join(&plugin.wasm_path);
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin wasm missing");
                continue;
            }
        };
        let hook_name = hook.to_string();
        let payload_owned = payload.to_string();
        let result =
            tokio::task::spawn_blocking(move || invoke_action(&bytes, &hook_name, &payload_owned))
                .await;
        match result {
            Ok(Ok(true)) => {
                bump_hook_runs(pool, event, payload).await?;
            }
            Ok(Ok(false)) => {}
            Ok(Err(err)) => {
                tracing::error!(plugin = %plugin.id, hook = %hook, error = %err, "plugin trap");
            }
            Err(err) => {
                tracing::error!(plugin = %plugin.id, hook = %hook, error = %err, "plugin task failed");
            }
        }
    }
    Ok(())
}

pub async fn apply_filter(
    pool: &Pool,
    data_dir: &Path,
    filter_name: &str,
    input: &str,
) -> Result<String, AppError> {
    let mut current = input.to_string();
    for plugin in list_enabled(pool).await? {
        if plugin.wasm_path.is_empty() {
            continue;
        }
        let path = data_dir.join(&plugin.wasm_path);
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::error!(plugin = %plugin.id, error = %err, "plugin wasm missing");
                continue;
            }
        };
        let filter = filter_name.to_string();
        let value = current.clone();
        let result =
            tokio::task::spawn_blocking(move || invoke_filter(&bytes, &filter, &value)).await;
        match result {
            Ok(Ok(Some(next))) => current = next,
            Ok(Ok(None)) => {}
            Ok(Err(err)) => {
                tracing::error!(plugin = %plugin.id, filter = %filter_name, error = %err, "plugin filter failed");
            }
            Err(err) => {
                tracing::error!(plugin = %plugin.id, filter = %filter_name, error = %err, "plugin filter task failed");
            }
        }
    }
    Ok(current)
}

async fn bump_hook_runs(pool: &Pool, event: Event, payload: &str) -> Result<(), AppError> {
    let now = auth::now_rfc3339()?;
    let count_key = match event {
        Event::Publish => "plugin_publish_runs",
        Event::Comment => "plugin_comment_runs",
        Event::Login => "plugin_login_runs",
        Event::Upload => "plugin_upload_runs",
    };
    let last_key = match event {
        Event::Publish => "plugin_last_publish",
        Event::Comment => "plugin_last_comment",
        Event::Login => "plugin_last_login",
        Event::Upload => "plugin_last_upload",
    };
    settings::put_raw(pool, last_key, &now).await?;
    settings::put_raw(
        pool,
        "plugin_last_payload",
        &payload.chars().take(500).collect::<String>(),
    )
    .await?;
    let raw = settings::get_raw(pool, count_key).await?;
    let current = raw.parse::<i64>().unwrap_or(0);
    settings::put_raw(pool, count_key, &(current + 1).to_string()).await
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

fn write_wasm_bytes(
    store: &mut Store<()>,
    instance: &wasmtime::Instance,
    data: &[u8],
) -> Result<(i32, i32), AppError> {
    let alloc = instance
        .get_typed_func::<i32, i32>(&mut *store, "alloc")
        .map_err(|_| AppError::Invalid("Plugin must export alloc(i32) -> i32.".into()))?;
    let memory = instance
        .get_memory(&mut *store, "memory")
        .ok_or_else(|| AppError::Invalid("Plugin must export memory.".into()))?;
    let len = i32::try_from(data.len())
        .map_err(|_| AppError::Invalid("Plugin payload too large.".into()))?;
    let ptr = alloc
        .call(&mut *store, len)
        .map_err(|err| AppError::Invalid(format!("WASM alloc trap: {err}")))?;
    let start =
        usize::try_from(ptr).map_err(|_| AppError::Invalid("Bad plugin alloc pointer.".into()))?;
    let end = start
        .checked_add(data.len())
        .ok_or_else(|| AppError::Invalid("Bad plugin payload range.".into()))?;
    let mem = memory.data_mut(&mut *store);
    let dst = mem
        .get_mut(start..end)
        .ok_or_else(|| AppError::Invalid("Plugin alloc out of memory bounds.".into()))?;
    dst.copy_from_slice(data);
    Ok((ptr, len))
}

fn read_wasm_utf8(
    store: &mut Store<()>,
    instance: &wasmtime::Instance,
    ptr: i32,
    len: i32,
    max_bytes: usize,
) -> Result<String, AppError> {
    let memory = instance
        .get_memory(&mut *store, "memory")
        .ok_or_else(|| AppError::Invalid("Plugin must export memory.".into()))?;
    let start =
        usize::try_from(ptr).map_err(|_| AppError::Invalid("Bad plugin pointer.".into()))?;
    let len = usize::try_from(len).map_err(|_| AppError::Invalid("Bad plugin length.".into()))?;
    if len == 0 || len > max_bytes {
        return Err(AppError::Invalid("Plugin output length invalid.".into()));
    }
    let end = start
        .checked_add(len)
        .ok_or_else(|| AppError::Invalid("Bad plugin length.".into()))?;
    let slice = memory
        .data(&*store)
        .get(start..end)
        .ok_or_else(|| AppError::Invalid("Plugin output outside memory.".into()))?;
    std::str::from_utf8(slice)
        .map(ToOwned::to_owned)
        .map_err(|_| AppError::Invalid("Plugin output must be UTF-8.".into()))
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
    let html = read_wasm_utf8(&mut store, &instance, ptr, len, MAX_EDITOR_HTML)?;
    let cleaned = crate::render::clean_editor_html(&html);
    Ok(Some(
        cleaned.replace(EDITOR_BODY_TOKEN, &escape_html(body_markdown)),
    ))
}

fn invoke_action(bytes: &[u8], export: &str, payload: &str) -> Result<bool, AppError> {
    let module = Module::new(engine(), bytes)
        .map_err(|err| AppError::Invalid(format!("WASM load failed: {err}")))?;
    let mut store = Store::new(engine(), ());
    store
        .set_fuel(PLUGIN_FUEL)
        .map_err(|err| AppError::Invalid(format!("Fuel: {err}")))?;
    let instance = wasmtime::Instance::new(&mut store, &module, &[])
        .map_err(|err| AppError::Invalid(format!("WASM instantiate failed: {err}")))?;
    if let Ok(func) = instance.get_typed_func::<(i32, i32), ()>(&mut store, export) {
        let (ptr, len) = write_wasm_bytes(&mut store, &instance, payload.as_bytes())?;
        func.call(&mut store, (ptr, len))
            .map_err(|err| AppError::Invalid(format!("WASM trap: {err}")))?;
        return Ok(true);
    }
    if let Ok(func) = instance.get_typed_func::<(), ()>(&mut store, export) {
        func.call(&mut store, ())
            .map_err(|err| AppError::Invalid(format!("WASM trap: {err}")))?;
        return Ok(true);
    }
    Ok(false)
}

fn invoke_filter(bytes: &[u8], export: &str, input: &str) -> Result<Option<String>, AppError> {
    let module = Module::new(engine(), bytes)
        .map_err(|err| AppError::Invalid(format!("WASM load failed: {err}")))?;
    let mut store = Store::new(engine(), ());
    store
        .set_fuel(PLUGIN_FUEL)
        .map_err(|err| AppError::Invalid(format!("Fuel: {err}")))?;
    let instance = wasmtime::Instance::new(&mut store, &module, &[])
        .map_err(|err| AppError::Invalid(format!("WASM instantiate failed: {err}")))?;
    if let Ok(func) = instance.get_typed_func::<(i32, i32), (i32, i32)>(&mut store, export) {
        let (ptr, len) = write_wasm_bytes(&mut store, &instance, input.as_bytes())?;
        let (out_ptr, out_len) = func
            .call(&mut store, (ptr, len))
            .map_err(|err| AppError::Invalid(format!("WASM filter trap: {err}")))?;
        let out = read_wasm_utf8(&mut store, &instance, out_ptr, out_len, MAX_FILTER_BYTES)?;
        return Ok(Some(out));
    }
    if let Ok(func) = instance.get_typed_func::<(i32, i32), i64>(&mut store, export) {
        let (ptr, len) = write_wasm_bytes(&mut store, &instance, input.as_bytes())?;
        let packed = func
            .call(&mut store, (ptr, len))
            .map_err(|err| AppError::Invalid(format!("WASM filter trap: {err}")))?;
        let out_ptr = (packed >> 32) as i32;
        let out_len = (packed & 0xFFFF_FFFF) as i32;
        let out = read_wasm_utf8(&mut store, &instance, out_ptr, out_len, MAX_FILTER_BYTES)?;
        return Ok(Some(out));
    }
    Ok(None)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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
