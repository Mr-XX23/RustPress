use std::path::{Path, PathBuf};

use crate::db::Pool;

use crate::error::AppError;

pub const DEFAULT_THEME: &str = "default";

#[derive(Clone, Debug)]
pub struct ThemeInfo {
    pub slug: String,
    pub active: bool,
}

pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 40
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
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
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES ('active_theme', $1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(slug)
    .execute(pool)
    .await?;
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
        .map(|slug| ThemeInfo {
            active: slug == active,
            slug,
        })
        .collect()
}

pub async fn stylesheet(pool: &Pool, themes_dir: &Path) -> Result<String, AppError> {
    let active = active(pool).await?;
    if let Some(css) = stylesheet_for(themes_dir, &active) {
        return Ok(css);
    }
    Ok(read_css(themes_dir, DEFAULT_THEME).unwrap_or_default())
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

fn parent_slug(css: &str) -> Option<String> {
    for line in css.lines().take(20) {
        let line = line.trim().trim_start_matches('*').trim();
        if let Some(parent) = line.strip_prefix("Parent:") {
            let parent = parent.trim();
            if valid_slug(parent) {
                return Some(parent.to_string());
            }
        }
    }
    None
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
