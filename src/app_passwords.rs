use crate::db::Pool;

use crate::auth;
use crate::error::AppError;
use crate::users::User;

#[derive(Clone, Debug)]
pub struct AppPassword {
    pub id: i64,
    pub name: String,
    pub created_at: String,
}

pub async fn list(pool: &Pool, user_id: i64) -> Result<Vec<AppPassword>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, name, created_at FROM application_passwords WHERE user_id = $1 ORDER BY id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, created_at)| AppPassword {
            id,
            name,
            created_at,
        })
        .collect())
}

pub async fn create(pool: &Pool, user_id: i64, name: &str) -> Result<String, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Invalid("Enter a password name.".into()));
    }
    let secret = auth::random_token()?;
    let hash = auth::hash_password(&secret)?;
    let created_at = auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO application_passwords (user_id, name, password_hash, created_at, last_used_at)
         VALUES ($1, $2, $3, $4, NULL)",
    )
    .bind(user_id)
    .bind(name)
    .bind(hash)
    .bind(created_at)
    .execute(pool)
    .await?;
    Ok(secret)
}

pub async fn revoke(pool: &Pool, user_id: i64, id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM application_passwords WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn authenticate(
    pool: &Pool,
    login: &str,
    secret: &str,
) -> Result<Option<User>, AppError> {
    let Some((user, _)) = crate::users::find_by_login(pool, login).await? else {
        return Ok(None);
    };
    let rows = sqlx::query_as::<_, (i64, String)>(
        "SELECT id, password_hash FROM application_passwords WHERE user_id = $1",
    )
    .bind(user.id)
    .fetch_all(pool)
    .await?;
    for (id, hash) in rows {
        if auth::verify_password(secret, &hash) {
            let now = auth::now_rfc3339()?;
            sqlx::query("UPDATE application_passwords SET last_used_at = $1 WHERE id = $2")
                .bind(now)
                .bind(id)
                .execute(pool)
                .await?;
            return Ok(Some(user));
        }
    }
    Ok(None)
}
