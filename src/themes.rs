use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::db::Pool;
use crate::error::AppError;
use crate::settings;

pub const DEFAULT_THEME: &str = "default";

#[derive(Clone, Debug)]
pub struct ThemeInfo {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub parent: String,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Customizer {
    pub accent_color: String,
    pub bg_color: String,
    pub text_color: String,
    pub font_family: String,
    pub max_width: String,
    pub custom_css: String,
}

#[derive(Deserialize, Default)]
struct ThemeJson {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    parent: String,
}

pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 40
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

pub async fn active(pool: &Pool) -> Result<String, AppError> {
    let value: Option<String> =
        sqlx::query_scalar("SELECT value FROM settings WHERE key = 'active_theme'")
            .fetch_optional(pool)
            .await?;
    Ok(value
        .filter(|slug| valid_slug(slug))
        .unwrap_or_else(|| DEFAULT_THEME.to_string()))
}

pub async fn set_active(pool: &Pool, themes_dir: &Path, slug: &str) -> Result<(), AppError> {
    if !valid_slug(slug) || !available(themes_dir, slug) {
        return Err(AppError::Invalid("Choose an installed theme.".into()));
    }
    settings::put_raw(pool, "active_theme", slug).await
}

pub async fn load_customizer(pool: &Pool) -> Result<Customizer, AppError> {
    Ok(Customizer {
        accent_color: settings::get_raw(pool, "customizer_accent").await?,
        bg_color: settings::get_raw(pool, "customizer_bg").await?,
        text_color: settings::get_raw(pool, "customizer_text").await?,
        font_family: settings::get_raw(pool, "customizer_font").await?,
        max_width: settings::get_raw(pool, "customizer_width").await?,
        custom_css: settings::get_raw(pool, "customizer_css").await?,
    })
}

pub async fn save_customizer(pool: &Pool, input: &Customizer) -> Result<(), AppError> {
    let accent = input.accent_color.trim();
    let bg = input.bg_color.trim();
    let text = input.text_color.trim();
    for (label, color) in [
        ("Accent color", accent),
        ("Background color", bg),
        ("Text color", text),
    ] {
        if !color.is_empty() && !valid_hex_color(color) {
            return Err(AppError::Invalid(format!(
                "{label} must be a #RRGGBB hex color."
            )));
        }
    }
    let font = input.font_family.trim();
    if !matches!(font, "" | "system" | "sans" | "serif" | "mono") {
        return Err(AppError::Invalid("Choose a valid font family.".into()));
    }
    let width = input.max_width.trim();
    if !matches!(width, "" | "60rem" | "72rem" | "84rem") {
        return Err(AppError::Invalid("Choose a valid content width.".into()));
    }
    let css = input.custom_css.trim();
    if css.len() > 16 * 1024 {
        return Err(AppError::Invalid(
            "Custom CSS must be 16 KiB or smaller.".into(),
        ));
    }
    if css.to_ascii_lowercase().contains("</style") {
        return Err(AppError::Invalid(
            "Custom CSS cannot contain </style>.".into(),
        ));
    }
    settings::put_raw(pool, "customizer_accent", accent).await?;
    settings::put_raw(pool, "customizer_bg", bg).await?;
    settings::put_raw(pool, "customizer_text", text).await?;
    settings::put_raw(pool, "customizer_font", font).await?;
    settings::put_raw(pool, "customizer_width", width).await?;
    settings::put_raw(pool, "customizer_css", css).await?;
    Ok(())
}

pub fn list(themes_dir: &Path, active: &str) -> Vec<ThemeInfo> {
    let mut slugs = vec![DEFAULT_THEME.to_string()];
    if let Ok(entries) = std::fs::read_dir(themes_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if valid_slug(&name)
                && entry.path().join("style.css").is_file()
                && !slugs.contains(&name)
            {
                slugs.push(name);
            }
        }
    }
    slugs.sort();
    slugs
        .into_iter()
        .map(|slug| theme_info(themes_dir, &slug, slug == active))
        .collect()
}

fn theme_info(themes_dir: &Path, slug: &str, active: bool) -> ThemeInfo {
    let json = std::fs::read_to_string(themes_dir.join(slug).join("theme.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<ThemeJson>(&raw).ok())
        .unwrap_or_default();
    let css = read_css(themes_dir, slug).unwrap_or_default();
    let name = first_nonempty(&[
        &json.name,
        &css_header(&css, "Theme Name:").unwrap_or_default(),
        &title_case(slug),
    ]);
    let description = first_nonempty(&[
        &json.description,
        &css_header(&css, "Description:").unwrap_or_default(),
    ]);
    let author = first_nonempty(&[
        &json.author,
        &css_header(&css, "Author:").unwrap_or_default(),
    ]);
    let version = first_nonempty(&[
        &json.version,
        &css_header(&css, "Version:").unwrap_or_default(),
        "1.0.0",
    ]);
    let parent = first_nonempty(&[&json.parent, &parent_slug(&css).unwrap_or_default()]);
    ThemeInfo {
        slug: slug.to_string(),
        name,
        description,
        author,
        version,
        parent,
        active,
    }
}

pub async fn stylesheet(pool: &Pool, themes_dir: &Path) -> Result<String, AppError> {
    let active = active(pool).await?;
    let mut base = stylesheet_for(themes_dir, &active)
        .or_else(|| read_css(themes_dir, DEFAULT_THEME))
        .unwrap_or_default();
    let custom = load_customizer(pool).await?;
    let overrides = render_customizer_css(&custom);
    if !overrides.is_empty() {
        base.push('\n');
        base.push_str(&overrides);
    }
    Ok(base)
}

fn render_customizer_css(custom: &Customizer) -> String {
    let mut vars = Vec::new();
    if valid_hex_color(&custom.accent_color) {
        vars.push(format!("  --accent: {};", custom.accent_color));
    }
    if valid_hex_color(&custom.bg_color) {
        vars.push(format!("  --bg: {};", custom.bg_color));
    }
    if valid_hex_color(&custom.text_color) {
        vars.push(format!("  --ink: {};", custom.text_color));
    }
    match custom.font_family.as_str() {
        "sans" => vars.push("  --font-body: \"Plus Jakarta Sans\", system-ui, sans-serif;".into()),
        "serif" => vars.push("  --font-body: Georgia, \"Times New Roman\", serif;".into()),
        "mono" => {
            vars.push("  --font-body: ui-monospace, SFMono-Regular, Menlo, monospace;".into())
        }
        _ => {}
    }
    let mut out = String::new();
    if !vars.is_empty() {
        out.push_str(":root {\n");
        out.push_str(&vars.join("\n"));
        out.push_str("\n}\n");
        if matches!(custom.font_family.as_str(), "sans" | "serif" | "mono") {
            out.push_str("body.public-body { font-family: var(--font-body); }\n");
        }
    }
    if matches!(custom.max_width.as_str(), "60rem" | "72rem" | "84rem") {
        out.push_str(&format!(
            ".public-main, .site-header, .site-footer {{ max-inline-size: {}; }}\n",
            custom.max_width
        ));
    }
    if !custom.custom_css.trim().is_empty() {
        out.push_str(custom.custom_css.trim());
        out.push('\n');
    }
    out
}

fn stylesheet_for(themes_dir: &Path, slug: &str) -> Option<String> {
    let css = read_css(themes_dir, slug)?;
    let Some(parent) = parent_slug(&css).filter(|parent| parent != slug) else {
        return Some(css);
    };
    let parent_css = stylesheet_for(themes_dir, &parent)
        .or_else(|| read_css(themes_dir, DEFAULT_THEME))
        .unwrap_or_default();
    Some(format!("{parent_css}\n{css}"))
}

fn css_header(css: &str, prefix: &str) -> Option<String> {
    for line in css.lines().take(24) {
        let line = line.trim().trim_start_matches('*').trim();
        if let Some(rest) = line.strip_prefix(prefix) {
            let value = rest.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn parent_slug(css: &str) -> Option<String> {
    css_header(css, "Parent:").filter(|p| valid_slug(p))
}

fn first_nonempty(values: &[&str]) -> String {
    values
        .iter()
        .map(|v| v.trim())
        .find(|v| !v.is_empty())
        .unwrap_or("")
        .to_string()
}

fn title_case(slug: &str) -> String {
    let mut chars = slug.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn available(themes_dir: &Path, slug: &str) -> bool {
    slug == DEFAULT_THEME || themes_dir.join(slug).join("style.css").is_file()
}

fn read_css(themes_dir: &Path, slug: &str) -> Option<String> {
    if !valid_slug(slug) {
        return None;
    }
    let path: PathBuf = themes_dir.join(slug).join("style.css");
    std::fs::read_to_string(path).ok()
}

pub fn theme_source(themes_dir: &Path, active: &str, names: &[&str]) -> Option<String> {
    for slug in theme_chain(themes_dir, active) {
        for name in names {
            if let Some(html) = read_template(themes_dir, &slug, name) {
                return Some(html);
            }
        }
    }
    None
}

pub fn render_source(source: &str, ctx: impl serde::Serialize) -> Result<String, AppError> {
    let mut env = minijinja::Environment::new();
    env.add_template("theme.html", source)
        .map_err(|e| AppError::Template(e.to_string()))?;
    env.get_template("theme.html")
        .map_err(|e| AppError::Template(e.to_string()))?
        .render(minijinja::value::Serde(ctx))
        .map_err(|e| AppError::Template(e.to_string()))
}

fn theme_chain(themes_dir: &Path, active: &str) -> Vec<String> {
    let mut chain = Vec::new();
    if valid_slug(active) {
        chain.push(active.to_string());
        if let Some(css) = read_css(themes_dir, active)
            && let Some(parent) = parent_slug(&css).filter(|parent| parent != active)
        {
            chain.push(parent);
        }
    }
    if !chain.iter().any(|slug| slug == DEFAULT_THEME) {
        chain.push(DEFAULT_THEME.to_string());
    }
    chain
}

fn read_template(themes_dir: &Path, slug: &str, name: &str) -> Option<String> {
    if !valid_slug(slug)
        || !matches!(
            name,
            "home.html" | "single.html" | "page.html" | "archive.html" | "404.html"
        )
    {
        return None;
    }
    std::fs::read_to_string(themes_dir.join(slug).join(name)).ok()
}
