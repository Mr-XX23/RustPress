use std::env;

use crate::db::Pool;

use crate::error::AppError;

pub const DEFAULT_TITLE: &str = "RustPress";
pub const DEFAULT_TAGLINE: &str =
    "A publishing site with a focused admin and a readable public front.";
pub const DEFAULT_POSTS_PER_PAGE: i64 = 10;

#[derive(Clone, Debug)]
pub struct ReadingSettings {
    pub posts_per_page: i64,
    pub front_page_id: Option<i64>,
    pub posts_page_id: Option<i64>,
    pub discourage_search_engines: bool,
}

#[derive(Clone, Debug)]
pub struct DiscussionSettings {
    pub comments_enabled: bool,
    pub comments_auto_approve: bool,
}

#[derive(Clone, Debug)]
pub struct MembershipSettings {
    pub registration_enabled: bool,
    pub default_role: String,
}

#[derive(Clone, Debug)]
pub struct SiteSettings {
    pub title: String,
    pub tagline: String,
}

#[derive(Clone, Debug)]
pub struct MailSettings {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from: String,
    pub from_env: bool,
}

impl MailSettings {
    pub fn enabled(&self) -> bool {
        !self.host.is_empty() && self.from.contains('@')
    }

    pub fn local_plain(&self) -> bool {
        self.host == "127.0.0.1" || self.host == "localhost"
    }
}

#[derive(Clone, Debug)]
pub struct SmtpForm {
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
    pub from: String,
}

pub async fn load(pool: &Pool) -> Result<SiteSettings, AppError> {
    Ok(SiteSettings {
        title: get(pool, "site_title", DEFAULT_TITLE).await?,
        tagline: get(pool, "site_tagline", DEFAULT_TAGLINE).await?,
    })
}

pub async fn locale(pool: &Pool) -> Result<String, AppError> {
    let value = raw(pool, "locale").await?;
    if crate::i18n::valid_locale(&value) {
        Ok(value)
    } else {
        Ok("en".into())
    }
}

pub async fn footer_widget(pool: &Pool) -> Result<String, AppError> {
    raw(pool, "footer_widget").await
}

pub async fn permalink_style(pool: &Pool) -> Result<String, AppError> {
    let value = raw(pool, "permalink_style").await?;
    if valid_permalink(&value) {
        Ok(value)
    } else {
        Ok("slug".into())
    }
}

pub async fn reading(pool: &Pool) -> Result<ReadingSettings, AppError> {
    let posts_per_page = raw(pool, "posts_per_page")
        .await?
        .parse::<i64>()
        .ok()
        .filter(|n| (1..=100).contains(n))
        .unwrap_or(DEFAULT_POSTS_PER_PAGE);
    let front_page_id = raw(pool, "front_page_id")
        .await?
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0);
    let posts_page_id = raw(pool, "posts_page_id")
        .await?
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0);
    let discourage_search_engines = raw(pool, "discourage_search_engines").await? == "1";
    Ok(ReadingSettings {
        posts_per_page,
        front_page_id,
        posts_page_id,
        discourage_search_engines,
    })
}

pub async fn save_reading(
    pool: &Pool,
    posts_per_page: i64,
    front_page_id: Option<i64>,
    posts_page_id: Option<i64>,
    discourage_search_engines: bool,
) -> Result<(), AppError> {
    if !(1..=100).contains(&posts_per_page) {
        return Err(AppError::Invalid(
            "Posts per page must be between 1 and 100.".into(),
        ));
    }
    if front_page_id.is_some() && front_page_id == posts_page_id {
        return Err(AppError::Invalid(
            "Front page and posts page must be different pages.".into(),
        ));
    }
    put(pool, "posts_per_page", &posts_per_page.to_string()).await?;
    put(
        pool,
        "front_page_id",
        &front_page_id.map(|id| id.to_string()).unwrap_or_default(),
    )
    .await?;
    put(
        pool,
        "posts_page_id",
        &posts_page_id.map(|id| id.to_string()).unwrap_or_default(),
    )
    .await?;
    put(
        pool,
        "discourage_search_engines",
        if discourage_search_engines { "1" } else { "0" },
    )
    .await?;
    Ok(())
}

pub async fn discussion(pool: &Pool) -> Result<DiscussionSettings, AppError> {
    let enabled = raw(pool, "comments_enabled").await?;
    let auto_approve = raw(pool, "comments_auto_approve").await?;
    Ok(DiscussionSettings {
        comments_enabled: enabled != "0",
        comments_auto_approve: auto_approve == "1",
    })
}

pub async fn save_discussion(
    pool: &Pool,
    comments_enabled: bool,
    comments_auto_approve: bool,
) -> Result<(), AppError> {
    put(
        pool,
        "comments_enabled",
        if comments_enabled { "1" } else { "0" },
    )
    .await?;
    put(
        pool,
        "comments_auto_approve",
        if comments_auto_approve { "1" } else { "0" },
    )
    .await?;
    Ok(())
}

pub async fn membership(pool: &Pool) -> Result<MembershipSettings, AppError> {
    let registration_enabled = raw(pool, "registration_enabled").await? == "1";
    let role = raw(pool, "default_role").await?;
    let default_role = match role.as_str() {
        "subscriber" | "contributor" | "author" => role,
        _ => "subscriber".into(),
    };
    Ok(MembershipSettings {
        registration_enabled,
        default_role,
    })
}

pub async fn save_membership(
    pool: &Pool,
    registration_enabled: bool,
    default_role: &str,
) -> Result<(), AppError> {
    if !matches!(default_role, "subscriber" | "contributor" | "author") {
        return Err(AppError::Invalid(
            "Default role must be subscriber, contributor, or author.".into(),
        ));
    }
    put(
        pool,
        "registration_enabled",
        if registration_enabled { "1" } else { "0" },
    )
    .await?;
    put(pool, "default_role", default_role).await?;
    Ok(())
}

pub fn valid_permalink(style: &str) -> bool {
    matches!(style, "slug" | "post" | "date")
}

pub async fn chrome(pool: &Pool) -> Result<crate::i18n::Chrome, AppError> {
    let mut chrome = crate::i18n::chrome(&locale(pool).await?, footer_widget(pool).await?);
    chrome.noindex = reading(pool).await?.discourage_search_engines;
    chrome.footer_menu = crate::menus::footer_nav(pool).await?;
    Ok(chrome)
}

pub async fn save(
    pool: &Pool,
    title: &str,
    tagline: &str,
    locale: &str,
    footer_widget: &str,
    permalink_style: &str,
    smtp: &SmtpForm,
) -> Result<(), AppError> {
    validate(title, tagline)?;
    if !crate::i18n::valid_locale(locale) {
        return Err(AppError::Invalid("Choose English or Spanish.".into()));
    }
    if !valid_permalink(permalink_style) {
        return Err(AppError::Invalid("Choose a permalink style.".into()));
    }
    if footer_widget.chars().count() > 500 {
        return Err(AppError::Invalid(
            "Footer text must be 500 characters or fewer.".into(),
        ));
    }
    let smtp = validate_smtp(smtp)?;
    put(pool, "site_title", title.trim()).await?;
    put(pool, "site_tagline", tagline.trim()).await?;
    put(pool, "locale", locale).await?;
    put(pool, "footer_widget", footer_widget.trim()).await?;
    put(pool, "permalink_style", permalink_style).await?;
    put(pool, "smtp_host", &smtp.host).await?;
    put(pool, "smtp_port", &smtp.port).await?;
    put(pool, "smtp_username", &smtp.username).await?;
    if !smtp.password.is_empty() {
        put(pool, "smtp_password", &smtp.password).await?;
    }
    put(pool, "smtp_from", &smtp.from).await?;
    Ok(())
}

pub async fn mail(pool: &Pool) -> Result<MailSettings, AppError> {
    if let Some(host) = env_nonempty("RUSTPRESS_SMTP_HOST") {
        let port = parse_port(&env_or("RUSTPRESS_SMTP_PORT", "587"))?;
        return Ok(MailSettings {
            host,
            port,
            username: env_or("RUSTPRESS_SMTP_USERNAME", ""),
            password: env_or("RUSTPRESS_SMTP_PASSWORD", ""),
            from: env_or("RUSTPRESS_SMTP_FROM", ""),
            from_env: true,
        });
    }
    let port_raw = raw(pool, "smtp_port").await?;
    let port = if port_raw.is_empty() {
        587
    } else {
        parse_port(&port_raw)?
    };
    Ok(MailSettings {
        host: raw(pool, "smtp_host").await?,
        port,
        username: raw(pool, "smtp_username").await?,
        password: raw(pool, "smtp_password").await?,
        from: raw(pool, "smtp_from").await?,
        from_env: false,
    })
}

async fn get(pool: &Pool, key: &str, fallback: &str) -> Result<String, AppError> {
    let value = raw(pool, key).await?;
    if value.is_empty() {
        Ok(fallback.to_string())
    } else {
        Ok(value)
    }
}

async fn raw(pool: &Pool, key: &str) -> Result<String, AppError> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = $1")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(value.unwrap_or_default())
}

pub async fn put_raw(pool: &Pool, key: &str, value: &str) -> Result<(), AppError> {
    put(pool, key, value).await
}

pub async fn get_raw(pool: &Pool, key: &str) -> Result<String, AppError> {
    raw(pool, key).await
}

async fn put(pool: &Pool, key: &str, value: &str) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ($1, $2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

pub fn validate(title: &str, tagline: &str) -> Result<(), AppError> {
    let title = title.trim();
    let tagline = tagline.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(AppError::Invalid("Enter a site title.".into()));
    }
    if tagline.chars().count() > 240 {
        return Err(AppError::Invalid(
            "Tagline must be 240 characters or fewer.".into(),
        ));
    }
    Ok(())
}

fn validate_smtp(smtp: &SmtpForm) -> Result<SmtpForm, AppError> {
    let host = smtp.host.trim().to_string();
    let port = smtp.port.trim().to_string();
    let username = smtp.username.trim().to_string();
    let from = smtp.from.trim().to_string();
    if host.chars().count() > 253 || host.contains(char::is_whitespace) {
        return Err(AppError::Invalid("Enter a valid SMTP host.".into()));
    }
    if username.chars().count() > 200 || smtp.password.chars().count() > 200 {
        return Err(AppError::Invalid("SMTP login is too long.".into()));
    }
    if from.chars().count() > 254 {
        return Err(AppError::Invalid("Enter a valid from address.".into()));
    }
    if !host.is_empty() {
        parse_port(if port.is_empty() { "587" } else { &port })?;
        if !from.contains('@') {
            return Err(AppError::Invalid("Enter a from address for mail.".into()));
        }
    } else if !port.is_empty() {
        parse_port(&port)?;
    }
    Ok(SmtpForm {
        host,
        port: if port.is_empty() && !smtp.host.trim().is_empty() {
            "587".into()
        } else {
            port
        },
        username,
        password: smtp.password.clone(),
        from,
    })
}

fn parse_port(port: &str) -> Result<u16, AppError> {
    port.parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| AppError::Invalid("Enter a valid SMTP port.".into()))
}

fn env_nonempty(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.is_empty())
}

fn env_or(key: &str, default: &str) -> String {
    env_nonempty(key).unwrap_or_else(|| default.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_title() {
        assert!(validate("  ", "Hello").is_err());
        assert!(validate("Harbor", "Notes").is_ok());
    }

    #[test]
    fn rejects_smtp_host_without_from() {
        let smtp = SmtpForm {
            host: "127.0.0.1".into(),
            port: "2525".into(),
            username: String::new(),
            password: String::new(),
            from: String::new(),
        };
        assert!(validate_smtp(&smtp).is_err());
    }
}
