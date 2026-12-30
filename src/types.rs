use crate::db::Pool;

use crate::content;
use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct PostType {
    pub slug: String,
    pub label: String,
    pub public: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    pub value: String,
}

impl Field {
    pub fn is_media_field(&self) -> bool {
        let k = self.key.to_ascii_lowercase();
        let l = self.label.to_ascii_lowercase();
        [
            "photo", "image", "img", "logo", "banner", "cover", "avatar", "icon",
        ]
        .iter()
        .any(|needle| k.contains(needle) || l.contains(needle))
    }
}

#[derive(Clone, Debug)]
pub struct Taxonomy {
    pub slug: String,
    pub label: String,
}

pub async fn list_types(pool: &Pool) -> Result<Vec<PostType>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT slug, label, public FROM post_types ORDER BY label",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(slug, label, public)| PostType {
            slug,
            label,
            public: public != 0,
        })
        .collect())
}

pub async fn find_type(pool: &Pool, slug: &str) -> Result<Option<PostType>, AppError> {
    let row = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT slug, label, public FROM post_types WHERE slug = $1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(slug, label, public)| PostType {
        slug,
        label,
        public: public != 0,
    }))
}

pub async fn register_type(
    pool: &Pool,
    slug: &str,
    label: &str,
    public: bool,
) -> Result<(), AppError> {
    let slug = content::slugify(slug);
    let label = label.trim();
    if slug.is_empty() || matches!(slug.as_str(), "post" | "page") || label.is_empty() {
        return Err(AppError::Invalid("Enter a type slug and label.".into()));
    }
    sqlx::query("INSERT INTO post_types (slug, label, public) VALUES ($1, $2, $3)")
        .bind(&slug)
        .bind(label)
        .bind(if public { 1 } else { 0 })
        .execute(pool)
        .await
        .map_err(|err| match err {
            err if crate::db::unique_violation(&err) => {
                AppError::Invalid("That type already exists.".into())
            }
            other => other.into(),
        })?;
    Ok(())
}

pub async fn add_field(
    pool: &Pool,
    type_slug: &str,
    key: &str,
    label: &str,
) -> Result<(), AppError> {
    if find_type(pool, type_slug).await?.is_none() {
        return Err(AppError::Invalid("Unknown type.".into()));
    }
    let key = content::slugify(key);
    let label = label.trim();
    if key.is_empty() || label.is_empty() {
        return Err(AppError::Invalid("Enter a field key and label.".into()));
    }
    sqlx::query("INSERT INTO post_type_fields (type_slug, key, label) VALUES ($1, $2, $3)")
        .bind(type_slug)
        .bind(&key)
        .bind(label)
        .execute(pool)
        .await
        .map_err(|err| match err {
            err if crate::db::unique_violation(&err) => {
                AppError::Invalid("That field already exists.".into())
            }
            other => other.into(),
        })?;
    Ok(())
}

pub async fn fields_for(
    pool: &Pool,
    type_slug: &str,
    post_id: Option<i64>,
) -> Result<Vec<Field>, AppError> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT key, label FROM post_type_fields WHERE type_slug = $1 ORDER BY label",
    )
    .bind(type_slug)
    .fetch_all(pool)
    .await?;
    let mut fields = Vec::new();
    for (key, label) in rows {
        let value = if let Some(post_id) = post_id {
            sqlx::query_scalar("SELECT value FROM post_meta WHERE post_id = $1 AND key = $2")
                .bind(post_id)
                .bind(&key)
                .fetch_optional(pool)
                .await?
                .unwrap_or_default()
        } else {
            String::new()
        };
        fields.push(Field { key, label, value });
    }
    Ok(fields)
}

pub async fn save_meta(pool: &Pool, post_id: i64, key: &str, value: &str) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO post_meta (post_id, key, value) VALUES ($1, $2, $3)
         ON CONFLICT(post_id, key) DO UPDATE SET value = excluded.value",
    )
    .bind(post_id)
    .bind(key)
    .bind(value.trim())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_taxonomies(pool: &Pool) -> Result<Vec<Taxonomy>, AppError> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT slug, label FROM taxonomies WHERE slug NOT IN ('category', 'tag') ORDER BY label",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(slug, label)| Taxonomy { slug, label })
        .collect())
}

pub async fn register_taxonomy(pool: &Pool, slug: &str, label: &str) -> Result<(), AppError> {
    let slug = content::slugify(slug);
    let label = label.trim();
    if slug.is_empty() || label.is_empty() {
        return Err(AppError::Invalid("Enter a taxonomy slug and label.".into()));
    }
    sqlx::query("INSERT INTO taxonomies (slug, label) VALUES ($1, $2)")
        .bind(&slug)
        .bind(label)
        .execute(pool)
        .await
        .map_err(|err| match err {
            err if crate::db::unique_violation(&err) => {
                AppError::Invalid("That taxonomy already exists.".into())
            }
            other => other.into(),
        })?;
    Ok(())
}

pub async fn save_taxonomy_terms(
    pool: &Pool,
    post_id: i64,
    taxonomy: &str,
    raw: &str,
) -> Result<(), AppError> {
    content::replace_terms_for(pool, post_id, taxonomy, raw).await
}
