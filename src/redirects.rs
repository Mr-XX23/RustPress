use serde::{Deserialize, Serialize};

use crate::db::Pool;
use crate::error::AppError;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RedirectRule {
    pub id: i64,
    pub source_path: String,
    pub target_url: String,
    pub status_code: i64,
    pub hits: i64,
    pub created_at: String,
}

pub fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim().split('?').next().unwrap_or("").trim();
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    let with_slash = if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    };
    with_slash.trim_end_matches('/').to_ascii_lowercase()
}

pub async fn list(pool: &Pool) -> Result<Vec<RedirectRule>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String, i64, i64, String)>(
        "SELECT id, source_path, target_url, status_code, hits, created_at
         FROM redirects ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, source_path, target_url, status_code, hits, created_at)| RedirectRule {
                id,
                source_path,
                target_url,
                status_code,
                hits,
                created_at,
            },
        )
        .collect())
}

pub async fn create(
    pool: &Pool,
    source_path: &str,
    target_url: &str,
    status_code: i64,
) -> Result<(), AppError> {
    let source = normalize_path(source_path);
    if source == "/"
        || source.starts_with("/admin")
        || source.starts_with("/static")
        || source.len() > 300
    {
        return Err(AppError::Invalid(
            "Source path must start with / and cannot override /, /admin, or /static.".into(),
        ));
    }
    let target = target_url.trim();
    if target.is_empty()
        || target.len() > 500
        || (!target.starts_with('/')
            && !target.starts_with("https://")
            && !target.starts_with("http://"))
    {
        return Err(AppError::Invalid(
            "Target URL must start with /, http://, or https://.".into(),
        ));
    }
    if target == source {
        return Err(AppError::Invalid(
            "Source and target cannot be identical.".into(),
        ));
    }
    let code = if status_code == 302 { 302 } else { 301 };
    let now = crate::auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO redirects (source_path, target_url, status_code, hits, created_at)
         VALUES ($1, $2, $3, 0, $4)
         ON CONFLICT(source_path) DO UPDATE SET
           target_url = excluded.target_url,
           status_code = excluded.status_code",
    )
    .bind(&source)
    .bind(target)
    .bind(code)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &Pool, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM redirects WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn resolve_and_hit(pool: &Pool, path: &str) -> Result<Option<(String, u16)>, AppError> {
    let norm = normalize_path(path);
    let row = sqlx::query_as::<_, (i64, String, i64)>(
        "SELECT id, target_url, status_code FROM redirects WHERE source_path = $1",
    )
    .bind(&norm)
    .fetch_optional(pool)
    .await?;
    let Some((id, target, code)) = row else {
        return Ok(None);
    };
    let _ = sqlx::query("UPDATE redirects SET hits = hits + 1 WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await;
    let status = if code == 302 { 302 } else { 301 };
    Ok(Some((target, status)))
}
