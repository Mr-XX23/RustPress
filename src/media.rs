use std::path::{Path, PathBuf};

use crate::db::Pool;
use image::ImageReader;
use time::OffsetDateTime;

use crate::auth;
use crate::error::AppError;
use crate::users::User;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_UPLOAD_BYTES: usize = 32 * 1024 * 1024;
const THUMB_EDGE: u32 = 300;

#[derive(Clone, Debug)]
pub struct Media {
    pub id: i64,
    pub original_name: String,
    pub mime: String,
    pub bytes: i64,
    pub rel_path: String,
    pub alt: String,
    pub width: Option<i64>,
}

pub struct ServedUpload {
    pub disk: PathBuf,
    pub mime: String,
}

struct Detected {
    mime: &'static str,
    ext: &'static str,
    max_bytes: usize,
    image: bool,
}

impl Media {
    pub fn url(&self) -> String {
        format!("/uploads/{}", self.rel_path)
    }

    pub fn preview_url(&self) -> String {
        if self.width.is_some() {
            format!("/uploads/{}", thumb_rel_path(&self.rel_path))
        } else {
            self.url()
        }
    }

    pub fn is_image(&self) -> bool {
        self.mime.starts_with("image/")
    }

    pub fn is_audio(&self) -> bool {
        self.mime.starts_with("audio/")
    }

    pub fn is_video(&self) -> bool {
        self.mime.starts_with("video/")
    }

    pub fn markdown(&self) -> String {
        let label = if self.alt.is_empty() {
            self.original_name.as_str()
        } else {
            self.alt.as_str()
        };
        if self.is_image() {
            format!("![{label}]({})", self.url())
        } else {
            format!("[{label}]({})", self.url())
        }
    }
}

pub fn can_upload(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor" | "author")
}

pub async fn can_modify(pool: &Pool, user: &User, id: i64) -> Result<bool, AppError> {
    if matches!(user.role.as_str(), "admin" | "editor") {
        return Ok(true);
    }
    if user.role != "author" {
        return Ok(false);
    }
    let owner: Option<i64> = sqlx::query_scalar("SELECT owner_id FROM media WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(owner == Some(user.id))
}

pub async fn update_meta(
    pool: &Pool,
    id: i64,
    original_name: &str,
    alt: &str,
) -> Result<(), AppError> {
    let original = clean_original_name(original_name);
    let alt: String = alt.trim().chars().take(200).collect();
    let updated = sqlx::query("UPDATE media SET original_name = $1, alt = $2 WHERE id = $3")
        .bind(&original)
        .bind(&alt)
        .bind(id)
        .execute(pool)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::Invalid("Missing media item.".into()));
    }
    Ok(())
}

pub async fn delete(pool: &Pool, data_dir: &Path, id: i64) -> Result<bool, AppError> {
    let Some(item) = find_by_id(pool, id).await? else {
        return Ok(false);
    };
    sqlx::query("UPDATE posts SET featured_media_id = NULL WHERE featured_media_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    let deleted = sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    if deleted.rows_affected() == 0 {
        return Ok(false);
    }
    if let Ok(path) = disk_path(data_dir, &item.rel_path) {
        let _ = tokio::fs::remove_file(path).await;
    }
    if let Ok(thumb) = disk_path(data_dir, &thumb_rel_path(&item.rel_path)) {
        let _ = tokio::fs::remove_file(thumb).await;
    }
    Ok(true)
}

pub fn detect_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    detect_upload(bytes)
        .filter(|found| found.image)
        .map(|found| (found.mime, found.ext))
}

fn detect_upload(bytes: &[u8]) -> Option<Detected> {
    if bytes.len() >= 8 && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(image_type("image/png", "png"));
    }
    if bytes.len() >= 3 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(image_type("image/jpeg", "jpg"));
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return Some(image_type("image/gif", "gif"));
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some(image_type("image/webp", "webp"));
    }
    if bytes.starts_with(b"%PDF-") {
        return Some(file_type("application/pdf", "pdf", 16 * 1024 * 1024));
    }
    if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0)
    {
        return Some(file_type("audio/mpeg", "mp3", 16 * 1024 * 1024));
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WAVE" {
        return Some(file_type("audio/wav", "wav", 16 * 1024 * 1024));
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Some(file_type("video/mp4", "mp4", MAX_UPLOAD_BYTES));
    }
    if looks_like_svg(bytes) {
        return Some(Detected {
            mime: "image/svg+xml",
            ext: "svg",
            max_bytes: 2 * 1024 * 1024,
            image: true,
        });
    }
    None
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut s = text.trim_start_matches('\u{feff}').trim();
    loop {
        if let Some(rest) = s.strip_prefix("<?xml")
            && let Some(end) = rest.find("?>")
        {
            s = rest[end + 2..].trim_start();
            continue;
        }
        if let Some(rest) = s.strip_prefix("<!--")
            && let Some(end) = rest.find("-->")
        {
            s = rest[end + 3..].trim_start();
            continue;
        }
        if s.len() >= 9
            && s[..9].eq_ignore_ascii_case("<!doctype")
            && let Some(end) = s.find('>')
        {
            s = s[end + 1..].trim_start();
            continue;
        }
        break;
    }
    let starts_svg = s.len() >= 4
        && s[..4].eq_ignore_ascii_case("<svg")
        && s.as_bytes()
            .get(4)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/');
    starts_svg && s.to_ascii_lowercase().contains("</svg>")
}

fn validate_safe_svg(bytes: &[u8]) -> Result<(), AppError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| AppError::Invalid("SVG files must be valid UTF-8.".into()))?;
    let lower = text.to_ascii_lowercase();
    for forbidden in [
        "<!entity",
        "<?xml-stylesheet",
        "<script",
        "<foreignobject",
        "<iframe",
        "<object",
        "<embed",
        "<applet",
        "<meta",
        "<link",
        "javascript:",
        "vbscript:",
        "data:text/html",
    ] {
        if lower.contains(forbidden) {
            return Err(AppError::Invalid(
                "That SVG contains disallowed script or active content.".into(),
            ));
        }
    }
    // Reject inline DOM event handlers (e.g. onload=, onclick=, onerror=)
    let mut rest = lower.as_str();
    while let Some(pos) = rest.find("on") {
        let before = if pos == 0 {
            b' '
        } else {
            rest.as_bytes()[pos - 1]
        };
        let after = &rest[pos + 2..];
        if (before.is_ascii_whitespace() || before == b'/' || before == b'"' || before == b'\'')
            && let Some(name_len) = after
                .bytes()
                .position(|b| !b.is_ascii_alphabetic())
                .filter(|&len| (3..=24).contains(&len))
        {
            let tail = after[name_len..].trim_start();
            if tail.starts_with('=') {
                return Err(AppError::Invalid(
                    "That SVG contains disallowed event handler attributes.".into(),
                ));
            }
        }
        rest = &rest[pos + 2..];
    }
    Ok(())
}

fn image_type(mime: &'static str, ext: &'static str) -> Detected {
    Detected {
        mime,
        ext,
        max_bytes: MAX_BYTES,
        image: true,
    }
}

fn file_type(mime: &'static str, ext: &'static str, max_bytes: usize) -> Detected {
    Detected {
        mime,
        ext,
        max_bytes,
        image: false,
    }
}

pub fn validate_upload(
    original_name: &str,
    bytes: &[u8],
) -> Result<(&'static str, &'static str), AppError> {
    if bytes.is_empty() {
        return Err(AppError::Invalid("Choose a file.".into()));
    }
    let name = original_name.to_ascii_lowercase();
    if name.ends_with(".exe") || name.ends_with(".dll") || name.ends_with(".bat") {
        return Err(AppError::Invalid("That file type is not allowed.".into()));
    }
    let found = detect_upload(bytes).ok_or_else(|| {
        AppError::Invalid("Upload a JPEG, PNG, GIF, WebP, SVG, PDF, MP3, WAV, or MP4 file.".into())
    })?;
    if bytes.len() > found.max_bytes {
        return Err(AppError::Invalid(format!(
            "That file must be {} MiB or smaller.",
            found.max_bytes / (1024 * 1024)
        )));
    }
    if found.mime == "image/svg+xml" {
        validate_safe_svg(bytes)?;
    }
    Ok((found.mime, found.ext))
}

pub async fn list(pool: &Pool) -> Result<Vec<Media>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String, i64, String, String, Option<i64>)>(
        "SELECT id, original_name, mime, bytes, rel_path, alt, width
         FROM media ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_media).collect())
}

pub async fn find_by_id(pool: &Pool, id: i64) -> Result<Option<Media>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, i64, String, String, Option<i64>)>(
        "SELECT id, original_name, mime, bytes, rel_path, alt, width FROM media WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_media))
}

pub async fn find_by_rel_path(pool: &Pool, rel_path: &str) -> Result<Option<Media>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, i64, String, String, Option<i64>)>(
        "SELECT id, original_name, mime, bytes, rel_path, alt, width FROM media WHERE rel_path = $1",
    )
    .bind(rel_path)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_media))
}

pub async fn open_upload(
    pool: &Pool,
    data_dir: &Path,
    rel_path: &str,
) -> Result<Option<ServedUpload>, AppError> {
    if let Some(item) = find_by_rel_path(pool, rel_path).await? {
        let disk = disk_path(data_dir, &item.rel_path)?;
        return Ok(Some(ServedUpload {
            disk,
            mime: item.mime,
        }));
    }
    let Some(original) = original_for_thumb(rel_path) else {
        return Ok(None);
    };
    let Some(item) = find_image_stem(pool, &original).await? else {
        return Ok(None);
    };
    ensure_thumb(data_dir, &item).await?;
    Ok(Some(ServedUpload {
        disk: disk_path(data_dir, rel_path)?,
        mime: "image/jpeg".into(),
    }))
}

pub async fn store(
    pool: &Pool,
    data_dir: &Path,
    owner_id: i64,
    original_name: &str,
    alt: &str,
    bytes: &[u8],
) -> Result<Media, AppError> {
    let (mime, ext) = validate_upload(original_name, bytes)?;
    let now = OffsetDateTime::now_utc();
    let year = format!("{:04}", now.year());
    let month = format!("{:02}", u8::from(now.month()));
    let filename = format!("{}.{ext}", short_id()?);
    let rel_path = format!("{year}/{month}/{filename}");
    let path = disk_path(data_dir, &rel_path)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, bytes).await?;

    let (width, height) = if mime.starts_with("image/") && mime != "image/svg+xml" {
        make_thumb(data_dir, &rel_path)
            .await
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let created_at = auth::now_rfc3339()?;
    let original = clean_original_name(original_name);
    let alt = alt.trim().chars().take(200).collect::<String>();
    let result = sqlx::query_scalar(
        "INSERT INTO media (owner_id, filename, original_name, mime, bytes, rel_path, alt, width, height, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
    )
    .bind(owner_id)
    .bind(&filename)
    .bind(&original)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(&rel_path)
    .bind(&alt)
    .bind(width)
    .bind(height)
    .bind(&created_at)
    .fetch_one(pool)
    .await;

    match result {
        Ok(id) => {
            crate::hooks::fire(crate::hooks::Event::Upload);
            let payload = serde_json::json!({
                "event": "upload",
                "id": id,
                "mime": mime,
                "bytes": bytes.len(),
            })
            .to_string();
            let _ = crate::plugins::run_event_with_payload(
                pool,
                data_dir,
                crate::hooks::Event::Upload,
                &payload,
            )
            .await;
            Ok(Media {
                id,
                original_name: original,
                mime: mime.to_string(),
                bytes: bytes.len() as i64,
                rel_path,
                alt,
                width,
            })
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&path).await;
            let _ = tokio::fs::remove_file(disk_path(data_dir, &thumb_rel_path(&rel_path))?).await;
            Err(err.into())
        }
    }
}

pub fn disk_path(data_dir: &Path, rel_path: &str) -> Result<PathBuf, AppError> {
    if !safe_rel_path(rel_path) {
        return Err(AppError::Invalid("Invalid upload path.".into()));
    }
    let mut path = data_dir.join("uploads");
    for part in rel_path.split('/') {
        path.push(part);
    }
    Ok(path)
}

async fn ensure_thumb(data_dir: &Path, item: &Media) -> Result<(), AppError> {
    let thumb = disk_path(data_dir, &thumb_rel_path(&item.rel_path))?;
    if tokio::fs::try_exists(&thumb).await? {
        return Ok(());
    }
    let _ = make_thumb(data_dir, &item.rel_path).await;
    Ok(())
}

async fn make_thumb(
    data_dir: &Path,
    rel_path: &str,
) -> Result<(Option<i64>, Option<i64>), AppError> {
    let source = disk_path(data_dir, rel_path)?;
    let dest = disk_path(data_dir, &thumb_rel_path(rel_path))?;
    let made = tokio::task::spawn_blocking(move || write_thumb(&source, &dest))
        .await
        .map_err(|e| AppError::Invalid(format!("thumbnail: {e}")))?;
    Ok(made
        .map(|(width, height)| (Some(i64::from(width)), Some(i64::from(height))))
        .unwrap_or((None, None)))
}

fn write_thumb(source: &Path, dest: &Path) -> Option<(u32, u32)> {
    // shortcut: one 300px JPEG thumb; add medium/large sizes if themes need them
    let image = ImageReader::open(source).ok()?.decode().ok()?;
    let width = image.width();
    let height = image.height();
    let thumb = if width <= THUMB_EDGE && height <= THUMB_EDGE {
        image
    } else {
        image.thumbnail(THUMB_EDGE, THUMB_EDGE)
    };
    thumb.save(dest).ok()?;
    Some((width, height))
}

fn thumb_rel_path(rel_path: &str) -> String {
    let stem = rel_path
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(rel_path);
    format!("{stem}-thumb.jpg")
}

fn original_for_thumb(rel_path: &str) -> Option<String> {
    let (dir, file) = rel_path.rsplit_once('/')?;
    let stem = file.strip_suffix("-thumb.jpg")?;
    if stem.is_empty() {
        return None;
    }
    Some(format!("{dir}/{stem}"))
}

async fn find_image_stem(pool: &Pool, stem_path: &str) -> Result<Option<Media>, AppError> {
    for ext in ["png", "jpg", "gif", "webp"] {
        if let Some(item) = find_by_rel_path(pool, &format!("{stem_path}.{ext}")).await?
            && item.is_image()
        {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

fn row_to_media(row: (i64, String, String, i64, String, String, Option<i64>)) -> Media {
    Media {
        id: row.0,
        original_name: row.1,
        mime: row.2,
        bytes: row.3,
        rel_path: row.4,
        alt: row.5,
        width: row.6,
    }
}

fn safe_rel_path(rel_path: &str) -> bool {
    let parts: Vec<&str> = rel_path.split('/').collect();
    if parts.len() != 3 {
        return false;
    }
    let year_ok = parts[0].len() == 4 && parts[0].bytes().all(|b| b.is_ascii_digit());
    let month_ok = parts[1].len() == 2 && parts[1].bytes().all(|b| b.is_ascii_digit());
    let file_ok = !parts[2].is_empty()
        && parts[2]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    year_ok && month_ok && file_ok && !parts[2].contains("..")
}

fn clean_original_name(name: &str) -> String {
    let trimmed = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let cleaned: String = trimmed.chars().take(200).collect();
    if cleaned.is_empty() {
        "upload".into()
    } else {
        cleaned
    }
}

fn short_id() -> Result<String, AppError> {
    Ok(auth::random_token()?.chars().take(16).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_allowed_images_and_rejects_exe_bytes() {
        assert_eq!(
            detect_image(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]),
            Some(("image/png", "png"))
        );
        assert_eq!(
            detect_image(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(("image/jpeg", "jpg"))
        );
        assert_eq!(detect_image(b"GIF89a...."), Some(("image/gif", "gif")));
        assert_eq!(
            detect_image(b"RIFF\x00\x00\x00\x00WEBP"),
            Some(("image/webp", "webp"))
        );
        assert!(detect_image(b"MZ\x90\x00fake-exe").is_none());
        assert!(validate_upload("photo.png", b"not-an-image").is_err());
        assert!(
            validate_upload(
                "tool.exe",
                &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
            )
            .is_err()
        );
    }

    #[test]
    fn detects_pdf_audio_and_video() {
        assert_eq!(
            validate_upload("doc.pdf", b"%PDF-1.4\n").unwrap(),
            ("application/pdf", "pdf")
        );
        assert_eq!(
            validate_upload("clip.mp3", b"ID3....").unwrap(),
            ("audio/mpeg", "mp3")
        );
        assert_eq!(
            validate_upload("clip.wav", b"RIFF\x00\x00\x00\x00WAVEfmt ").unwrap(),
            ("audio/wav", "wav")
        );
        assert_eq!(
            validate_upload("clip.mp4", b"\x00\x00\x00\x18ftypisom").unwrap(),
            ("video/mp4", "mp4")
        );
    }

    #[test]
    fn allows_clean_svg_and_rejects_xss_svg() {
        let clean = br##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 12h20" stroke="#1b8271"/></svg>"##;
        assert_eq!(
            validate_upload("logo.svg", clean).unwrap(),
            ("image/svg+xml", "svg")
        );
        let script_svg =
            br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        assert!(validate_upload("bad.svg", script_svg).is_err());
        let handler_svg = br#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><rect width="10" height="10"/></svg>"#;
        assert!(validate_upload("bad2.svg", handler_svg).is_err());
        let xxe_svg =
            br#"<!DOCTYPE svg [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><svg>&xxe;</svg>"#;
        assert!(validate_upload("xxe.svg", xxe_svg).is_err());
    }

    #[test]
    fn rejects_path_escape() {
        let dir = Path::new("data");
        assert!(disk_path(dir, "../secret").is_err());
        assert!(disk_path(dir, "2026/12/../../etc/passwd").is_err());
        assert!(disk_path(dir, "2026/12/abcd.png").is_ok());
        assert!(disk_path(dir, "2026/12/abcd-thumb.jpg").is_ok());
    }
}
