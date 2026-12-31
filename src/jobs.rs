use std::path::PathBuf;
use std::time::Duration;

use crate::db::Pool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::auth;
use crate::content;
use crate::error::AppError;

pub fn spawn(pool: Pool, data_dir: PathBuf) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            if let Err(err) = tick(&pool, &data_dir).await {
                tracing::error!(error = %err, "scheduler tick failed");
            }
        }
    })
}

pub async fn tick(pool: &Pool, data_dir: &std::path::Path) -> Result<(), AppError> {
    enqueue(pool, "publish_scheduled").await?;
    enqueue(pool, "expire_sessions").await?;
    while let Some((id, kind)) = claim(pool).await? {
        let result = match kind.as_str() {
            "publish_scheduled" => content::publish_due(pool, data_dir).await.map(|_| ()),
            "expire_sessions" => expire_sessions(pool).await,
            _ => Err(AppError::Invalid(format!("Unknown job {kind}."))),
        };
        let status = if result.is_ok() { "done" } else { "failed" };
        sqlx::query("UPDATE jobs SET status = $1 WHERE id = $2")
            .bind(status)
            .bind(id)
            .execute(pool)
            .await?;
        result?;
    }
    Ok(())
}

async fn enqueue(pool: &Pool, kind: &str) -> Result<(), AppError> {
    let now = auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO jobs (kind, payload, run_at, status, attempts)
         SELECT $1, '{}', $2, 'queued', 0
         WHERE NOT EXISTS (
             SELECT 1 FROM jobs WHERE kind = $3 AND status IN ('queued', 'running')
         )",
    )
    .bind(kind)
    .bind(&now)
    .bind(kind)
    .execute(pool)
    .await?;
    Ok(())
}

async fn claim(pool: &Pool) -> Result<Option<(i64, String)>, AppError> {
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT id, kind FROM jobs WHERE status = 'queued' ORDER BY id LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let Some((id, kind)) = row else {
        return Ok(None);
    };
    let updated = sqlx::query(
        "UPDATE jobs SET status = 'running', attempts = attempts + 1
         WHERE id = $1 AND status = 'queued'",
    )
    .bind(id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(None);
    }
    Ok(Some((id, kind)))
}

async fn expire_sessions(pool: &Pool) -> Result<(), AppError> {
    let rows = sqlx::query_as::<_, (String, String)>("SELECT id, expires_at FROM sessions")
        .fetch_all(pool)
        .await?;
    for (id, expires_at) in rows {
        if auth::is_expired(&expires_at) {
            sqlx::query("DELETE FROM sessions WHERE id = $1")
                .bind(id)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

pub fn parse_schedule(input: &str) -> Result<String, AppError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(AppError::Invalid("Choose a schedule time.".into()));
    }
    if let Ok(when) = OffsetDateTime::parse(input, &Rfc3339) {
        return when
            .format(&Rfc3339)
            .map_err(|e| AppError::Invalid(format!("Schedule time: {e}")));
    }
    let format =
        time::format_description::parse_borrowed::<2>("[year]-[month]-[day]T[hour]:[minute]")
            .map_err(|e| AppError::Invalid(format!("Schedule time: {e}")))?;
    let parsed = time::PrimitiveDateTime::parse(input, &format)
        .map_err(|_| AppError::Invalid("Use a UTC date and time.".into()))?;
    parsed
        .assume_utc()
        .format(&Rfc3339)
        .map_err(|e| AppError::Invalid(format!("Schedule time: {e}")))
}

pub fn schedule_input_value(rfc3339: &str) -> String {
    OffsetDateTime::parse(rfc3339, &Rfc3339)
        .ok()
        .map(|when| {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}",
                when.year(),
                u8::from(when.month()),
                when.day(),
                when.hour(),
                when.minute()
            )
        })
        .unwrap_or_default()
}

pub fn is_due(rfc3339: &str) -> bool {
    OffsetDateTime::parse(rfc3339, &Rfc3339)
        .map(|when| when <= OffsetDateTime::now_utc())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_datetime_local_as_utc() {
        let value = parse_schedule("2026-12-25T08:30").unwrap();
        assert!(value.starts_with("2026-12-25T08:30:00"));
        assert!(parse_schedule("").is_err());
    }
}
