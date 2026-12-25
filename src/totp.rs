use totp_rs::{Algorithm, Secret, TOTP};

use crate::error::AppError;

pub fn generate_secret() -> Result<String, AppError> {
    let secret = Secret::generate_secret();
    Ok(secret.to_encoded().to_string())
}

pub fn verify_code(secret_b32: &str, code: &str) -> Result<bool, AppError> {
    let secret = Secret::Encoded(secret_b32.to_string())
        .to_bytes()
        .map_err(|e| AppError::Auth(format!("totp secret: {e}")))?;
    let totp = TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret,
        Some("RustPress".to_string()),
        "user".to_string(),
    )
    .map_err(|e| AppError::Auth(format!("totp: {e}")))?;
    totp.check_current(code)
        .map_err(|e| AppError::Auth(format!("totp: {e}")))
}

pub fn provisioning_uri(secret_b32: &str, login: &str) -> String {
    if let Ok(secret) = Secret::Encoded(secret_b32.to_string()).to_bytes()
        && let Ok(totp) = TOTP::new(
            Algorithm::SHA1,
            6,
            1,
            30,
            secret,
            Some("RustPress".to_string()),
            login.to_string(),
        )
    {
        return totp.get_url();
    }
    format!("otpauth://totp/RustPress:{login}?secret={secret_b32}&issuer=RustPress")
}
