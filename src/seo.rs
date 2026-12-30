use serde::{Deserialize, Serialize};

use crate::content::Post;
use crate::db::Pool;
use crate::error::AppError;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeoMeta {
    pub title: String,
    pub description: String,
    pub og_image: String,
    pub noindex: bool,
}

pub async fn load(pool: &Pool, post_id: i64) -> Result<SeoMeta, AppError> {
    let row = sqlx::query_as::<_, (String, String, String, i64)>(
        "SELECT seo_title, seo_description, seo_og_image, seo_noindex FROM post_seo WHERE post_id = $1",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await?;
    Ok(match row {
        Some((title, description, og_image, noindex)) => SeoMeta {
            title,
            description,
            og_image,
            noindex: noindex != 0,
        },
        None => SeoMeta::default(),
    })
}

pub async fn save(pool: &Pool, post_id: i64, meta: &SeoMeta) -> Result<(), AppError> {
    let title = meta.title.trim();
    let desc = meta.description.trim();
    let og = meta.og_image.trim();
    if title.len() > 200 || desc.len() > 400 || og.len() > 500 {
        return Err(AppError::Invalid("SEO metadata field is too long.".into()));
    }
    if !og.is_empty()
        && !og.starts_with('/')
        && !og.starts_with("https://")
        && !og.starts_with("http://")
    {
        return Err(AppError::Invalid(
            "OG image must be a relative /uploads/... path or http(s):// URL.".into(),
        ));
    }
    sqlx::query(
        "INSERT INTO post_seo (post_id, seo_title, seo_description, seo_og_image, seo_noindex)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT(post_id) DO UPDATE SET
           seo_title = excluded.seo_title,
           seo_description = excluded.seo_description,
           seo_og_image = excluded.seo_og_image,
           seo_noindex = excluded.seo_noindex",
    )
    .bind(post_id)
    .bind(title)
    .bind(desc)
    .bind(og)
    .bind(if meta.noindex { 1i64 } else { 0i64 })
    .execute(pool)
    .await?;
    Ok(())
}

fn abs_url(public_url: &str, path: &str) -> String {
    if path.starts_with("https://") || path.starts_with("http://") {
        return path.to_string();
    }
    let base = public_url.trim_end_matches('/');
    if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

pub struct HeadMetaInput<'a> {
    pub public_url: &'a str,
    pub site_title: &'a str,
    pub post: &'a Post,
    pub author_name: &'a str,
    pub featured_url: &'a str,
    pub view_path: &'a str,
    pub meta: &'a SeoMeta,
    pub allow_excerpt_fallback: bool,
    pub allow_markdown_fallback: bool,
}

pub fn build_head_meta(input: HeadMetaInput<'_>) -> (String, String, String, String) {
    let HeadMetaInput {
        public_url,
        site_title,
        post,
        author_name,
        featured_url,
        view_path,
        meta,
        allow_excerpt_fallback,
        allow_markdown_fallback,
    } = input;
    let effective_title = if meta.title.trim().is_empty() {
        post.title.clone()
    } else {
        meta.title.trim().to_string()
    };
    let effective_desc = if !meta.description.trim().is_empty() {
        meta.description
            .trim()
            .chars()
            .take(160)
            .collect::<String>()
    } else if allow_excerpt_fallback && !post.excerpt.trim().is_empty() {
        post.excerpt.trim().chars().take(160).collect::<String>()
    } else if allow_markdown_fallback {
        post.body_markdown
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .chars()
            .take(160)
            .collect::<String>()
    } else {
        String::new()
    };
    let og_raw = if !meta.og_image.trim().is_empty() {
        meta.og_image.trim()
    } else {
        featured_url.trim()
    };
    let og_image = if og_raw.is_empty() {
        String::new()
    } else {
        abs_url(public_url, og_raw)
    };
    let canonical = abs_url(public_url, view_path);
    let og_type = if post.post_type == "page" {
        "website"
    } else {
        "article"
    };
    let schema_type = if post.post_type == "page" {
        "WebPage"
    } else {
        "Article"
    };

    let mut ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": schema_type,
        "headline": effective_title,
        "name": effective_title,
        "url": canonical,
        "publisher": {
            "@type": "Organization",
            "name": site_title,
        }
    });
    if !effective_desc.is_empty() {
        ld["description"] = serde_json::Value::String(effective_desc.clone());
    }
    if !og_image.is_empty() {
        ld["image"] = serde_json::Value::String(og_image.clone());
    }
    if !author_name.trim().is_empty() {
        ld["author"] = serde_json::json!({
            "@type": "Person",
            "name": author_name,
        });
    }
    if let Some(published) = post.published_at.as_deref()
        && !published.is_empty()
    {
        ld["datePublished"] = serde_json::Value::String(published.to_string());
    }
    let ld_json = serde_json::to_string(&ld)
        .unwrap_or_default()
        .replace('<', "\\u003c");

    let esc = rustpress_visual_editor::escape;
    let mut tags = format!(
        "<link rel=\"canonical\" href=\"{}\"><meta property=\"og:type\" content=\"{og_type}\"><meta property=\"og:site_name\" content=\"{}\"><meta property=\"og:title\" content=\"{}\"><meta property=\"og:url\" content=\"{}\">",
        esc(&canonical),
        esc(site_title),
        esc(&effective_title),
        esc(&canonical),
    );
    if meta.noindex {
        tags.push_str("<meta name=\"robots\" content=\"noindex, nofollow\">");
    }
    if !effective_desc.is_empty() {
        tags.push_str(&format!(
            "<meta name=\"description\" content=\"{}\"><meta property=\"og:description\" content=\"{}\"><meta name=\"twitter:description\" content=\"{}\">",
            esc(&effective_desc),
            esc(&effective_desc),
            esc(&effective_desc),
        ));
    }
    if !og_image.is_empty() {
        tags.push_str(&format!(
            "<meta property=\"og:image\" content=\"{}\"><meta name=\"twitter:card\" content=\"summary_large_image\"><meta name=\"twitter:image\" content=\"{}\">",
            esc(&og_image),
            esc(&og_image),
        ));
    } else {
        tags.push_str("<meta name=\"twitter:card\" content=\"summary\">");
    }
    tags.push_str(&format!(
        "<meta name=\"twitter:title\" content=\"{}\"><script type=\"application/ld+json\">{ld_json}</script>",
        esc(&effective_title),
    ));

    (effective_title, effective_desc, og_image, tags)
}
