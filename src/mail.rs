use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::error::AppError;
use crate::settings::MailSettings;

pub async fn send_reset(mail: &MailSettings, to: &str, reset_url: &str) -> Result<(), AppError> {
    send_text(
        mail,
        to,
        "Reset your RustPress password",
        format!(
            "Open this link to choose a new password. It expires in one hour.\n\n{reset_url}\n"
        ),
    )
    .await
}

pub async fn send_verification(
    mail: &MailSettings,
    to: &str,
    verify_url: &str,
) -> Result<(), AppError> {
    send_text(
        mail,
        to,
        "Verify your RustPress email",
        format!(
            "Open this link to verify your email and finish creating your account. It expires in one hour.\n\n{verify_url}\n"
        ),
    )
    .await
}

pub async fn send_test(mail: &MailSettings, to: &str) -> Result<(), AppError> {
    send_text(
        mail,
        to,
        "RustPress SMTP test email",
        "This is a test email from RustPress Site Health. Your SMTP configuration is working.\n"
            .into(),
    )
    .await
}

pub async fn send_text(
    mail: &MailSettings,
    to: &str,
    subject: &str,
    body: String,
) -> Result<(), AppError> {
    if !mail.enabled() {
        return Err(AppError::Config("SMTP is not configured.".into()));
    }
    let from: Mailbox = mail
        .from
        .parse()
        .map_err(|_| AppError::Config("SMTP from address is invalid.".into()))?;
    let to: Mailbox = to
        .parse()
        .map_err(|_| AppError::Invalid("Enter a valid email.".into()))?;
    let email = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .body(body)
        .map_err(|e| AppError::Config(format!("mail: {e}")))?;

    let mut builder = if mail.local_plain() {
        // shortcut: localhost SMTP stays plaintext so a local listener can verify reset mail; use STARTTLS for remote hosts
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&mail.host).port(mail.port)
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::relay(&mail.host)
            .map_err(|e| AppError::Config(format!("smtp: {e}")))?
            .port(mail.port)
    };
    if !mail.username.is_empty() {
        builder = builder.credentials(Credentials::new(
            mail.username.clone(),
            mail.password.clone(),
        ));
    }
    builder
        .build()
        .send(email)
        .await
        .map_err(|e| AppError::Config(format!("smtp: {e}")))?;
    Ok(())
}
