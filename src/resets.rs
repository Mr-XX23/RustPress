use crate::db::Pool;

use crate::auth;
use crate::error::AppError;
use crate::mail;
use crate::settings;
use crate::users;

pub async fn request(pool: &Pool, public_url: &str, email: &str) -> Result<(), AppError> {
    let email = email.trim();
    if !email.contains('@') || email.len() > 254 {
        return Ok(());
    }
    let Some(user_id) = users::find_id_by_email(pool, email).await? else {
        return Ok(());
    };
    let mail_settings = settings::mail(pool).await?;
    if !mail_settings.enabled() {
        return Ok(());
    }
    let token = auth::random_token()?;
    let token_hash = auth::hash_token(&token);
    let now = auth::now_rfc3339()?;
    let expires_at = auth::reset_expires_at_rfc3339()?;
    sqlx::query("UPDATE password_resets SET used_at = $1 WHERE user_id = $2 AND used_at IS NULL")
        .bind(&now)
        .bind(user_id)
        .execute(pool)
        .await?;
    let reset_id: i64 = sqlx::query_scalar(
        "INSERT INTO password_resets (user_id, token_hash, expires_at, used_at)
         VALUES ($1, $2, $3, NULL) RETURNING id",
    )
    .bind(user_id)
    .bind(&token_hash)
    .bind(&expires_at)
    .fetch_one(pool)
    .await?;
    let reset_url = format!("{public_url}/admin/reset/confirm?token={token}");
    if let Err(err) = mail::send_reset(&mail_settings, email, &reset_url).await {
        sqlx::query("DELETE FROM password_resets WHERE id = $1")
            .bind(reset_id)
            .execute(pool)
            .await?;
        return Err(err);
    }
    Ok(())
}

pub async fn token_ok(pool: &Pool, token: &str) -> Result<bool, AppError> {
    Ok(load_open(pool, token).await?.is_some())
}

pub async fn consume(
    pool: &Pool,
    token: &str,
    password: &str,
    confirm: &str,
) -> Result<(), AppError> {
    if password != confirm {
        return Err(AppError::Invalid("Passwords do not match.".into()));
    }
    if password.len() < 8 {
        return Err(AppError::Invalid(
            "Password must be at least 8 characters.".into(),
        ));
    }
    let Some((id, user_id)) = load_open(pool, token).await? else {
        return Err(AppError::Invalid(
            "This reset link is invalid or has expired.".into(),
        ));
    };
    let now = auth::now_rfc3339()?;
    let claimed =
        sqlx::query("UPDATE password_resets SET used_at = $1 WHERE id = $2 AND used_at IS NULL")
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
    if claimed.rows_affected() != 1 {
        return Err(AppError::Invalid(
            "This reset link is invalid or has expired.".into(),
        ));
    }
    users::set_password(pool, user_id, password).await?;
    users::delete_user_sessions(pool, user_id).await?;
    Ok(())
}

async fn load_open(pool: &Pool, token: &str) -> Result<Option<(i64, i64)>, AppError> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(None);
    }
    let token_hash = auth::hash_token(token);
    let row = sqlx::query_as::<_, (i64, i64, String, Option<String>)>(
        "SELECT id, user_id, expires_at, used_at FROM password_resets WHERE token_hash = $1",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    let Some((id, user_id, expires_at, used_at)) = row else {
        return Ok(None);
    };
    if used_at.is_some() || auth::is_expired(&expires_at) {
        return Ok(None);
    }
    Ok(Some((id, user_id)))
}
