use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::http::{HeaderMap, header};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::error::AppError;

pub const COOKIE_NAME: &str = "rustpress_session";
pub const TOTP_CHALLENGE_COOKIE: &str = "rustpress_totp";
const SESSION_DAYS: i64 = 7;
const TOTP_CHALLENGE_MINUTES: i64 = 10;
pub const LOGIN_FAILURE_DELAY: std::time::Duration = std::time::Duration::from_secs(1);

pub async fn delay_failed_login() {
    tokio::time::sleep(LOGIN_FAILURE_DELAY).await;
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AppError::Auth(format!("hash: {e}")))
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    Argon2::default()
        .verify_password(password.as_bytes(), password_hash)
        .is_ok()
}

pub fn random_token() -> Result<String, AppError> {
    Ok(hex(&random_bytes(32)?))
}

pub fn hash_token(token: &str) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn reset_expires_at_rfc3339() -> Result<String, AppError> {
    (OffsetDateTime::now_utc() + Duration::hours(1))
        .format(&Rfc3339)
        .map_err(|e| AppError::Auth(format!("time: {e}")))
}

pub fn now_rfc3339() -> Result<String, AppError> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|e| AppError::Auth(format!("time: {e}")))
}

pub fn expires_at_rfc3339() -> Result<String, AppError> {
    (OffsetDateTime::now_utc() + Duration::days(SESSION_DAYS))
        .format(&Rfc3339)
        .map_err(|e| AppError::Auth(format!("time: {e}")))
}

pub fn is_expired(expires_at: &str) -> bool {
    match OffsetDateTime::parse(expires_at, &Rfc3339) {
        Ok(when) => when <= OffsetDateTime::now_utc(),
        Err(_) => true,
    }
}

pub fn session_cookie(id: &str, secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{COOKIE_NAME}={id}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{secure_flag}",
        SESSION_DAYS * 24 * 60 * 60
    )
}

pub fn clear_session_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!("{COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure_flag}")
}

pub fn challenge_expires_at_rfc3339() -> Result<String, AppError> {
    (OffsetDateTime::now_utc() + Duration::minutes(TOTP_CHALLENGE_MINUTES))
        .format(&Rfc3339)
        .map_err(|e| AppError::Auth(format!("time: {e}")))
}

pub fn totp_challenge_cookie(id: &str, secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    let max_age = TOTP_CHALLENGE_MINUTES * 60;
    format!(
        "{TOTP_CHALLENGE_COOKIE}={id}; HttpOnly; SameSite=Lax; Path=/admin/login/totp; Max-Age={max_age}{secure_flag}"
    )
}

pub fn clear_totp_challenge_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{TOTP_CHALLENGE_COOKIE}=; HttpOnly; SameSite=Lax; Path=/admin/login/totp; Max-Age=0{secure_flag}"
    )
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&format!("{name}="))
            && !value.is_empty()
        {
            return Some(value.to_string());
        }
    }
    None
}

fn random_bytes(len: usize) -> Result<Vec<u8>, AppError> {
    let mut buf = vec![0u8; len];
    getrandom::fill(&mut buf).map_err(|e| AppError::Auth(format!("rng: {e}")))?;
    Ok(buf)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_round_trip() {
        let hash = hash_password("correct-horse").unwrap();
        assert!(verify_password("correct-horse", &hash));
        assert!(!verify_password("wrong-password", &hash));
        assert!(!hash.contains("correct-horse"));
    }
}
