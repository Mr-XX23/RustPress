use crate::db::Pool;

use crate::auth;
use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct User {
    pub id: i64,
    pub login: String,
    pub role: String,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub csrf_token: String,
    pub user: User,
}

pub async fn user_count(pool: &Pool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn create_admin(
    pool: &Pool,
    login: &str,
    email: &str,
    password: &str,
) -> Result<i64, AppError> {
    let hash = auth::hash_password(password)?;
    let created_at = auth::now_rfc3339()?;
    let id = sqlx::query_scalar(
        "INSERT INTO users (login, email, password_hash, display_name, role, created_at)
         VALUES ($1, $2, $3, $4, 'admin', $5) RETURNING id",
    )
    .bind(login)
    .bind(email)
    .bind(hash)
    .bind(login)
    .bind(created_at)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: i64,
    pub login: String,
    pub email: String,
    pub display_name: String,
    pub role: String,
}

pub fn is_admin(user: &User) -> bool {
    user.role == "admin"
}

pub fn can_manage_pages(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor")
}

pub fn can_write_posts(user: &User) -> bool {
    matches!(
        user.role.as_str(),
        "admin" | "editor" | "author" | "contributor"
    )
}

pub fn can_publish(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor" | "author")
}

pub fn valid_role(role: &str) -> bool {
    matches!(
        role,
        "admin" | "editor" | "author" | "contributor" | "subscriber"
    )
}

pub async fn list_accounts(pool: &Pool) -> Result<Vec<Account>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, login, email, display_name, role FROM users ORDER BY login",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, login, email, display_name, role)| Account {
            id,
            login,
            email,
            display_name,
            role,
        })
        .collect())
}

pub async fn find_account_by_login(pool: &Pool, login: &str) -> Result<Option<Account>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, login, email, display_name, role FROM users WHERE login = $1",
    )
    .bind(login)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, login, email, display_name, role)| Account {
        id,
        login,
        email,
        display_name,
        role,
    }))
}

pub async fn update_profile(
    pool: &Pool,
    user_id: i64,
    display_name: &str,
    email: &str,
    current_password: &str,
    new_password: &str,
) -> Result<(), AppError> {
    let display_name = display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 80 {
        return Err(AppError::Invalid(
            "Enter a display name (1–80 characters).".into(),
        ));
    }
    let email = email.trim();
    if !email.contains('@') || email.len() > 254 {
        return Err(AppError::Invalid("Enter a valid email.".into()));
    }
    if !new_password.is_empty() {
        if new_password.len() < 8 {
            return Err(AppError::Invalid(
                "Password must be at least 8 characters.".into(),
            ));
        }
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(pool)
            .await?;
        if !auth::verify_password(current_password, &hash) {
            return Err(AppError::Invalid("Current password did not match.".into()));
        }
    }
    sqlx::query("UPDATE users SET display_name = $1, email = $2 WHERE id = $3")
        .bind(display_name)
        .bind(email)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|err| match err {
            err if crate::db::unique_violation(&err) => {
                AppError::Invalid("Email is already used.".into())
            }
            other => other.into(),
        })?;
    if !new_password.is_empty() {
        set_password(pool, user_id, new_password).await?;
    }
    Ok(())
}

pub async fn find_account(pool: &Pool, id: i64) -> Result<Option<Account>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, String, String)>(
        "SELECT id, login, email, display_name, role FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, login, email, display_name, role)| Account {
        id,
        login,
        email,
        display_name,
        role,
    }))
}

pub async fn create_account_with_hash(
    pool: &Pool,
    login: &str,
    email: &str,
    password_hash: &str,
    role: &str,
) -> Result<i64, AppError> {
    if !valid_role(role) {
        return Err(AppError::Invalid("Choose a valid role.".into()));
    }
    let created_at = auth::now_rfc3339()?;
    let result = sqlx::query_scalar(
        "INSERT INTO users (login, email, password_hash, display_name, role, created_at)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(login.trim())
    .bind(email.trim())
    .bind(password_hash)
    .bind(login.trim())
    .bind(role)
    .bind(created_at)
    .fetch_one(pool)
    .await;
    match result {
        Ok(id) => Ok(id),
        Err(err) if crate::db::unique_violation(&err) => {
            Err(AppError::Invalid("Login or email is already used.".into()))
        }
        Err(err) => Err(err.into()),
    }
}

pub async fn create_account(
    pool: &Pool,
    login: &str,
    email: &str,
    password: &str,
    role: &str,
) -> Result<i64, AppError> {
    validate_setup(login, email, password).map_err(|msg| AppError::Invalid(msg.into()))?;
    let hash = auth::hash_password(password)?;
    create_account_with_hash(pool, login, email, &hash, role).await
}

pub async fn update_account(
    pool: &Pool,
    id: i64,
    email: &str,
    role: &str,
    password: &str,
) -> Result<(), AppError> {
    let Some(account) = find_account(pool, id).await? else {
        return Err(AppError::Invalid("Missing user.".into()));
    };
    if !email.contains('@') || email.len() > 254 {
        return Err(AppError::Invalid("Enter a valid email.".into()));
    }
    if !valid_role(role) {
        return Err(AppError::Invalid("Choose a valid role.".into()));
    }
    if account.role == "admin" && role != "admin" && admin_count(pool).await? < 2 {
        return Err(AppError::Invalid("Keep at least one admin.".into()));
    }
    sqlx::query("UPDATE users SET email = $1, role = $2 WHERE id = $3")
        .bind(email.trim())
        .bind(role)
        .bind(id)
        .execute(pool)
        .await
        .map_err(|err| match err {
            err if crate::db::unique_violation(&err) => {
                AppError::Invalid("Login or email is already used.".into())
            }
            other => other.into(),
        })?;
    if !password.is_empty() {
        if password.len() < 8 {
            return Err(AppError::Invalid(
                "Password must be at least 8 characters.".into(),
            ));
        }
        let hash = auth::hash_password(password)?;
        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
            .bind(hash)
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn delete_account(pool: &Pool, id: i64, actor_id: i64) -> Result<(), AppError> {
    delete_account_reassign(pool, id, actor_id, None).await
}

pub async fn delete_account_reassign(
    pool: &Pool,
    id: i64,
    actor_id: i64,
    reassign_to: Option<i64>,
) -> Result<(), AppError> {
    if id == actor_id {
        return Err(AppError::Invalid(
            "You cannot delete your own account.".into(),
        ));
    }
    let Some(account) = find_account(pool, id).await? else {
        return Err(AppError::Invalid("Missing user.".into()));
    };
    if account.role == "admin" && admin_count(pool).await? < 2 {
        return Err(AppError::Invalid("Keep at least one admin.".into()));
    }
    let owned: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE author_id = $1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if owned > 0 {
        let Some(target_id) = reassign_to.filter(|target| *target > 0 && *target != id) else {
            return Err(AppError::Invalid(
                "Choose another user to reassign this user’s posts before deleting.".into(),
            ));
        };
        if find_account(pool, target_id).await?.is_none() {
            return Err(AppError::Invalid(
                "Reassign target user does not exist.".into(),
            ));
        }
        sqlx::query("UPDATE posts SET author_id = $1 WHERE author_id = $2")
            .bind(target_id)
            .bind(id)
            .execute(pool)
            .await?;
        sqlx::query("UPDATE media SET owner_id = $1 WHERE owner_id = $2")
            .bind(target_id)
            .bind(id)
            .execute(pool)
            .await?;
        sqlx::query("UPDATE revisions SET author_id = $1 WHERE author_id = $2")
            .bind(target_id)
            .bind(id)
            .execute(pool)
            .await?;
    }
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn admin_count(pool: &Pool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn find_id_by_email(pool: &Pool, email: &str) -> Result<Option<i64>, AppError> {
    let id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(pool)
        .await?;
    Ok(id)
}

pub async fn set_password(pool: &Pool, user_id: i64, password: &str) -> Result<(), AppError> {
    if password.len() < 8 {
        return Err(AppError::Invalid(
            "Password must be at least 8 characters.".into(),
        ));
    }
    let hash = auth::hash_password(password)?;
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(hash)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_user_sessions(pool: &Pool, user_id: i64) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn find_by_login(pool: &Pool, login: &str) -> Result<Option<(User, String)>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT id, login, role, password_hash FROM users WHERE login = $1",
    )
    .bind(login)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, login, role, password_hash)| (User { id, login, role }, password_hash)))
}

pub async fn create_session(pool: &Pool, user_id: i64) -> Result<Session, AppError> {
    let id = auth::random_token()?;
    let csrf_token = auth::random_token()?;
    let expires_at = auth::expires_at_rfc3339()?;
    sqlx::query(
        "INSERT INTO sessions (id, user_id, csrf_token, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(&csrf_token)
    .bind(expires_at)
    .execute(pool)
    .await?;
    let user = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, login, role FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(Session {
        id,
        csrf_token,
        user: User {
            id: user.0,
            login: user.1,
            role: user.2,
        },
    })
}

pub async fn load_session(pool: &Pool, session_id: &str) -> Result<Option<Session>, AppError> {
    let row = sqlx::query_as::<_, (String, String, String, i64, String, String)>(
        "SELECT s.id, s.csrf_token, s.expires_at, u.id, u.login, u.role
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.id = $1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;

    let Some((id, csrf_token, expires_at, user_id, login, role)) = row else {
        return Ok(None);
    };
    if auth::is_expired(&expires_at) {
        delete_session(pool, &id).await?;
        return Ok(None);
    }
    Ok(Some(Session {
        id,
        csrf_token,
        user: User {
            id: user_id,
            login,
            role,
        },
    }))
}

pub async fn delete_session(pool: &Pool, session_id: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn totp_enabled(pool: &Pool, user_id: i64) -> Result<bool, AppError> {
    let row: Option<(i64,)> = sqlx::query_as("SELECT totp_enabled FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|(enabled,)| enabled != 0).unwrap_or(false))
}

pub async fn totp_secret(pool: &Pool, user_id: i64) -> Result<Option<String>, AppError> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT totp_secret FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.and_then(|(secret,)| secret))
}

pub async fn set_totp_secret(pool: &Pool, user_id: i64, secret: &str) -> Result<(), AppError> {
    sqlx::query("UPDATE users SET totp_secret = $1, totp_enabled = 0 WHERE id = $2")
        .bind(secret)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn enable_totp(pool: &Pool, user_id: i64) -> Result<(), AppError> {
    let updated =
        sqlx::query("UPDATE users SET totp_enabled = 1 WHERE id = $1 AND totp_secret IS NOT NULL")
            .bind(user_id)
            .execute(pool)
            .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::Invalid("Set up authenticator first.".into()));
    }
    Ok(())
}

pub async fn disable_totp(pool: &Pool, user_id: i64) -> Result<(), AppError> {
    sqlx::query("UPDATE users SET totp_enabled = 0, totp_secret = NULL WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn create_login_challenge(pool: &Pool, user_id: i64) -> Result<String, AppError> {
    let id = auth::random_token()?;
    let expires_at = auth::challenge_expires_at_rfc3339()?;
    sqlx::query("INSERT INTO login_challenges (id, user_id, expires_at) VALUES ($1, $2, $3)")
        .bind(&id)
        .bind(user_id)
        .bind(&expires_at)
        .execute(pool)
        .await?;
    Ok(id)
}

pub async fn consume_login_challenge(pool: &Pool, challenge_id: &str) -> Result<i64, AppError> {
    let row = sqlx::query_as::<_, (i64, String)>(
        "SELECT user_id, expires_at FROM login_challenges WHERE id = $1",
    )
    .bind(challenge_id)
    .fetch_optional(pool)
    .await?;
    let Some((user_id, expires_at)) = row else {
        return Err(AppError::Auth("Sign in again.".into()));
    };
    sqlx::query("DELETE FROM login_challenges WHERE id = $1")
        .bind(challenge_id)
        .execute(pool)
        .await?;
    if auth::is_expired(&expires_at) {
        return Err(AppError::Auth("That sign-in step expired.".into()));
    }
    Ok(user_id)
}

pub fn validate_setup(login: &str, email: &str, password: &str) -> Result<(), &'static str> {
    if login.len() < 3
        || login.len() > 32
        || !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Login must be 3-32 letters, numbers, or underscore.");
    }
    if !email.contains('@') || email.len() > 254 {
        return Err("Enter a valid email.");
    }
    if password.len() < 8 {
        return Err("Password must be at least 8 characters.");
    }
    Ok(())
}
