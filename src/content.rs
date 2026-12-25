use crate::db::Pool;

use crate::auth;
use crate::error::AppError;
use crate::users::User;

const RESERVED_SLUGS: &[&str] = &[
    "admin", "setup", "search", "category", "tag", "feed", "uploads", "static",
];

#[derive(Clone, Debug)]
pub struct Post {
    pub id: i64,
    pub author_id: i64,
    pub post_type: String,
    pub status: String,
    pub title: String,
    pub slug: String,
    pub body_markdown: String,
    pub excerpt: String,
}

#[derive(Clone, Debug)]
pub struct Revision {
    pub id: i64,
    pub title: String,
    pub created_at: String,
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

pub fn can_edit(user: &User, author_id: i64) -> bool {
    if user.role == "subscriber" {
        return false;
    }
    matches!(user.role.as_str(), "admin" | "editor") || user.id == author_id
}

pub struct DashboardCounts {
    pub posts: i64,
    pub pages: i64,
    pub published: i64,
    pub drafts: i64,
}

pub async fn dashboard_counts(pool: &Pool) -> Result<DashboardCounts, AppError> {
    Ok(DashboardCounts {
        posts: sqlx::query_scalar(
            "SELECT COUNT(*) FROM posts WHERE post_type = 'post' AND status != 'trash'",
        )
        .fetch_one(pool)
        .await?,
        pages: sqlx::query_scalar(
            "SELECT COUNT(*) FROM posts WHERE post_type = 'page' AND status != 'trash'",
        )
        .fetch_one(pool)
        .await?,
        published: sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE status = 'published'")
            .fetch_one(pool)
            .await?,
        drafts: sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE status = 'draft'")
            .fetch_one(pool)
            .await?,
    })
}

pub async fn list_admin(
    pool: &Pool,
    post_type: &str,
    author_id: Option<i64>,
) -> Result<Vec<Post>, AppError> {
    let rows = if let Some(author_id) = author_id {
        sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
             FROM posts WHERE post_type = $1 AND author_id = $2 ORDER BY updated_at DESC",
        )
        .bind(post_type)
        .bind(author_id)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
             FROM posts WHERE post_type = $1 ORDER BY updated_at DESC",
        )
        .bind(post_type)
        .fetch_all(pool)
        .await?
    };
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn list_published_posts(pool: &Pool, limit: i64) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
         FROM posts
         WHERE post_type = 'post' AND status = 'published'
         ORDER BY published_at DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn list_published(pool: &Pool, post_type: &str) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
         FROM posts
         WHERE post_type = $1 AND status = 'published'
         ORDER BY published_at DESC",
    )
    .bind(post_type)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn find_published(pool: &Pool, slug: &str) -> Result<Option<Post>, AppError> {
    let row = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
         FROM posts
         WHERE slug = $1 AND status = 'published'
           AND (
             post_type IN ('post', 'page')
             OR post_type IN (SELECT slug FROM post_types WHERE public = 1)
           )
         ORDER BY CASE post_type WHEN 'page' THEN 0 ELSE 1 END
         LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_post))
}

pub async fn find_by_id(pool: &Pool, id: i64) -> Result<Option<Post>, AppError> {
    let row = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
         FROM posts WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_post))
}

#[derive(Clone, Debug)]
pub struct Term {
    pub name: String,
    pub slug: String,
    pub taxonomy: String,
}

pub struct SaveInput<'a> {
    pub existing_id: Option<i64>,
    pub author_id: i64,
    pub post_type: &'a str,
    pub title: &'a str,
    pub slug_input: &'a str,
    pub body_markdown: &'a str,
    pub status: &'a str,
    pub scheduled_at: &'a str,
    pub categories: &'a str,
    pub tags: &'a str,
}

pub async fn save(
    pool: &Pool,
    data_dir: &std::path::Path,
    input: SaveInput<'_>,
) -> Result<i64, AppError> {
    let SaveInput {
        existing_id,
        author_id,
        post_type,
        title,
        slug_input,
        body_markdown,
        status,
        scheduled_at: scheduled_input,
        categories,
        tags,
    } = input;
    if title.trim().is_empty() {
        return Err(AppError::Invalid("Title is required.".into()));
    }
    if !matches!(
        status,
        "draft" | "pending" | "published" | "private" | "scheduled"
    ) {
        return Err(AppError::Invalid("Invalid status.".into()));
    }
    let role: String = sqlx::query_scalar("SELECT role FROM users WHERE id = $1")
        .bind(author_id)
        .fetch_one(pool)
        .await?;
    let status = if role == "contributor" && status != "draft" && status != "pending" {
        "pending"
    } else {
        status
    };
    let scheduled_at = if status == "scheduled" {
        Some(crate::jobs::parse_schedule(scheduled_input)?)
    } else {
        None
    };
    let mut slug = slugify(if slug_input.trim().is_empty() {
        title
    } else {
        slug_input
    });
    if slug.is_empty() || RESERVED_SLUGS.contains(&slug.as_str()) {
        return Err(AppError::Invalid("Choose a different slug.".into()));
    }
    slug = unique_slug(pool, post_type, &slug, existing_id).await?;

    let now = auth::now_rfc3339()?;
    let excerpt = excerpt_from(body_markdown);
    let published_at = if status == "published" {
        Some(now.clone())
    } else {
        None
    };

    if let Some(id) = existing_id {
        let current = find_by_id(pool, id)
            .await?
            .ok_or_else(|| AppError::Invalid("Missing post.".into()))?;
        if current.title != title.trim() || current.body_markdown != body_markdown {
            insert_revision(
                pool,
                id,
                author_id,
                &current.title,
                &current.body_markdown,
                &now,
            )
            .await?;
        }
        let published_at = if status == "published" {
            current_published_at(pool, id).await?.or(published_at)
        } else {
            None
        };
        sqlx::query(
            "UPDATE posts SET title = $1, slug = $2, body_markdown = $3, excerpt = $4, status = $5,
             published_at = $6, scheduled_at = $7, updated_at = $8 WHERE id = $9",
        )
        .bind(title.trim())
        .bind(&slug)
        .bind(body_markdown)
        .bind(&excerpt)
        .bind(status)
        .bind(published_at)
        .bind(&scheduled_at)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;
        sync_terms(pool, id, post_type, categories, tags).await?;
        if status == "published" {
            crate::hooks::fire(crate::hooks::Event::Publish);
            crate::plugins::run_event(pool, data_dir, crate::hooks::Event::Publish).await?;
        }
        Ok(id)
    } else {
        let id = sqlx::query_scalar(
            "INSERT INTO posts (author_id, post_type, status, title, slug, body_markdown, excerpt,
             published_at, scheduled_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
        )
        .bind(author_id)
        .bind(post_type)
        .bind(status)
        .bind(title.trim())
        .bind(&slug)
        .bind(body_markdown)
        .bind(&excerpt)
        .bind(published_at)
        .bind(&scheduled_at)
        .bind(&now)
        .bind(&now)
        .fetch_one(pool)
        .await?;
        sync_terms(pool, id, post_type, categories, tags).await?;
        if status == "published" {
            crate::hooks::fire(crate::hooks::Event::Publish);
            crate::plugins::run_event(pool, data_dir, crate::hooks::Event::Publish).await?;
        }
        Ok(id)
    }
}

pub async fn list_revisions(pool: &Pool, post_id: i64) -> Result<Vec<Revision>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, title, created_at FROM revisions
         WHERE post_id = $1 ORDER BY created_at DESC, id DESC",
    )
    .bind(post_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, created_at)| Revision {
            id,
            title,
            created_at,
        })
        .collect())
}

pub async fn restore_revision(
    pool: &Pool,
    post_id: i64,
    revision_id: i64,
    author_id: i64,
) -> Result<(), AppError> {
    let current = find_by_id(pool, post_id)
        .await?
        .ok_or_else(|| AppError::Invalid("Missing post.".into()))?;
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT title, body_markdown FROM revisions WHERE id = $1 AND post_id = $2")
            .bind(revision_id)
            .bind(post_id)
            .fetch_optional(pool)
            .await?;
    let Some((title, body_markdown)) = row else {
        return Err(AppError::Invalid("Missing revision.".into()));
    };
    let now = auth::now_rfc3339()?;
    insert_revision(
        pool,
        post_id,
        author_id,
        &current.title,
        &current.body_markdown,
        &now,
    )
    .await?;
    let excerpt = excerpt_from(&body_markdown);
    sqlx::query(
        "UPDATE posts SET title = $1, body_markdown = $2, excerpt = $3, updated_at = $4 WHERE id = $5",
    )
    .bind(&title)
    .bind(&body_markdown)
    .bind(&excerpt)
    .bind(&now)
    .bind(post_id)
    .execute(pool)
    .await?;
    Ok(())
}

async fn insert_revision(
    pool: &Pool,
    post_id: i64,
    author_id: i64,
    title: &str,
    body_markdown: &str,
    created_at: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO revisions (post_id, author_id, title, body_markdown, created_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(post_id)
    .bind(author_id)
    .bind(title)
    .bind(body_markdown)
    .bind(created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn scheduled_at(pool: &Pool, id: i64) -> Result<String, AppError> {
    let value: Option<String> = sqlx::query_scalar("SELECT scheduled_at FROM posts WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    Ok(value.unwrap_or_default())
}

pub async fn publish_due(pool: &Pool, data_dir: &std::path::Path) -> Result<u64, AppError> {
    let rows = sqlx::query_as::<_, (i64, Option<String>)>(
        "SELECT id, scheduled_at FROM posts WHERE status = 'scheduled'",
    )
    .fetch_all(pool)
    .await?;
    let now = auth::now_rfc3339()?;
    let mut published = 0;
    for (id, scheduled_at) in rows {
        let Some(scheduled_at) = scheduled_at.filter(|value| crate::jobs::is_due(value)) else {
            continue;
        };
        sqlx::query(
            "UPDATE posts SET status = 'published', published_at = $1, scheduled_at = NULL, updated_at = $2
             WHERE id = $3 AND status = 'scheduled'",
        )
        .bind(&scheduled_at)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;
        crate::hooks::fire(crate::hooks::Event::Publish);
        crate::plugins::run_event(pool, data_dir, crate::hooks::Event::Publish).await?;
        published += 1;
    }
    Ok(published)
}

pub async fn set_status(pool: &Pool, id: i64, status: &str) -> Result<(), AppError> {
    let now = auth::now_rfc3339()?;
    sqlx::query("UPDATE posts SET status = $1, updated_at = $2 WHERE id = $3")
        .bind(status)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn unique_slug(
    pool: &Pool,
    post_type: &str,
    base: &str,
    existing_id: Option<i64>,
) -> Result<String, AppError> {
    let mut slug = base.to_string();
    let mut n = 2;
    loop {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM posts WHERE post_type = $1 AND slug = $2 AND status != 'trash'",
        )
        .bind(post_type)
        .bind(&slug)
        .fetch_optional(pool)
        .await?;
        match found {
            Some(id) if existing_id != Some(id) => {
                slug = format!("{base}-{n}");
                n += 1;
            }
            _ => return Ok(slug),
        }
    }
}

async fn current_published_at(pool: &Pool, id: i64) -> Result<Option<String>, AppError> {
    let value: Option<String> = sqlx::query_scalar("SELECT published_at FROM posts WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    Ok(value)
}

pub async fn terms_for_post(
    pool: &Pool,
    post_id: i64,
    taxonomy: &str,
) -> Result<Vec<Term>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT t.name, t.slug, t.taxonomy
         FROM terms t
         JOIN post_terms pt ON pt.term_id = t.id
         WHERE pt.post_id = $1 AND t.taxonomy = $2
         ORDER BY t.name",
    )
    .bind(post_id)
    .bind(taxonomy)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(name, slug, taxonomy)| Term {
            name,
            slug,
            taxonomy,
        })
        .collect())
}

pub async fn term_names(pool: &Pool, post_id: i64, taxonomy: &str) -> Result<String, AppError> {
    let terms = terms_for_post(pool, post_id, taxonomy).await?;
    Ok(terms
        .into_iter()
        .map(|term| term.name)
        .collect::<Vec<_>>()
        .join(", "))
}

pub async fn find_term(pool: &Pool, taxonomy: &str, slug: &str) -> Result<Option<Term>, AppError> {
    let row = sqlx::query_as::<_, (String, String, String)>(
        "SELECT name, slug, taxonomy FROM terms WHERE taxonomy = $1 AND slug = $2",
    )
    .bind(taxonomy)
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(name, slug, taxonomy)| Term {
        name,
        slug,
        taxonomy,
    }))
}

pub async fn list_published_for_term(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT p.id, p.author_id, p.post_type, p.status, p.title, p.slug, p.body_markdown, p.excerpt
         FROM posts p
         JOIN post_terms pt ON pt.post_id = p.id
         JOIN terms t ON t.id = pt.term_id
         WHERE t.taxonomy = $1 AND t.slug = $2 AND p.post_type = 'post' AND p.status = 'published'
         ORDER BY p.published_at DESC",
    )
    .bind(taxonomy)
    .bind(slug)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn search_published(pool: &Pool, query: &str) -> Result<Vec<Post>, AppError> {
    let needle = query.trim();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    if crate::db::is_postgres() {
        let pattern = format!("%{needle}%");
        let rows = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt
             FROM posts
             WHERE post_type = 'post' AND status = 'published'
               AND (title ILIKE $1 OR body_markdown ILIKE $1)
             ORDER BY published_at DESC
             LIMIT 20",
        )
        .bind(&pattern)
        .fetch_all(pool)
        .await?;
        return Ok(rows.into_iter().map(row_to_post).collect());
    }
    // shortcut: FTS5 matches whole tokens, not substrings; add prefix queries if visitors need them
    let Some(match_query) = fts_query(needle) else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query_as::<_, (i64, i64, String, String, String, String, String, String)>(
        "SELECT p.id, p.author_id, p.post_type, p.status, p.title, p.slug, p.body_markdown, p.excerpt
         FROM posts_fts
         JOIN posts p ON p.id = posts_fts.rowid
         WHERE posts_fts MATCH $1
           AND p.post_type = 'post' AND p.status = 'published'
         ORDER BY p.published_at DESC
         LIMIT 20",
    )
    .bind(&match_query)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

#[derive(Clone, Debug)]
pub struct FeedPost {
    pub title: String,
    pub slug: String,
    pub excerpt: String,
    pub published_at: String,
}

pub async fn list_feed_posts(pool: &Pool, limit: i64) -> Result<Vec<FeedPost>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, Option<String>)>(
        "SELECT title, slug, excerpt, published_at
         FROM posts
         WHERE post_type = 'post' AND status = 'published'
         ORDER BY published_at DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_feed).collect())
}

pub async fn list_feed_for_term(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
) -> Result<Vec<FeedPost>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, Option<String>)>(
        "SELECT p.title, p.slug, p.excerpt, p.published_at
         FROM posts p
         JOIN post_terms pt ON pt.post_id = p.id
         JOIN terms t ON t.id = pt.term_id
         WHERE t.taxonomy = $1 AND t.slug = $2 AND p.post_type = 'post' AND p.status = 'published'
         ORDER BY p.published_at DESC
         LIMIT 20",
    )
    .bind(taxonomy)
    .bind(slug)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_feed).collect())
}

fn row_to_feed(row: (String, String, String, Option<String>)) -> FeedPost {
    FeedPost {
        title: row.0,
        slug: row.1,
        excerpt: row.2,
        published_at: row.3.unwrap_or_default(),
    }
}

fn fts_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .take(12)
        .map(|token| format!("\"{token}\""))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

async fn sync_terms(
    pool: &Pool,
    post_id: i64,
    post_type: &str,
    categories: &str,
    tags: &str,
) -> Result<(), AppError> {
    if post_type != "post" {
        return Ok(());
    }
    replace_terms(pool, post_id, "category", categories).await?;
    replace_terms(pool, post_id, "tag", tags).await?;
    Ok(())
}

pub async fn replace_terms_for(
    pool: &Pool,
    post_id: i64,
    taxonomy: &str,
    raw: &str,
) -> Result<(), AppError> {
    replace_terms(pool, post_id, taxonomy, raw).await
}

async fn replace_terms(
    pool: &Pool,
    post_id: i64,
    taxonomy: &str,
    raw: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "DELETE FROM post_terms
         WHERE post_id = $1 AND term_id IN (SELECT id FROM terms WHERE taxonomy = $2)",
    )
    .bind(post_id)
    .bind(taxonomy)
    .execute(pool)
    .await?;

    for name in split_terms(raw) {
        let slug = slugify(&name);
        if slug.is_empty() {
            continue;
        }
        let term_id = ensure_term(pool, taxonomy, &name, &slug).await?;
        sqlx::query(
            "INSERT INTO post_terms (post_id, term_id) VALUES ($1, $2)
             ON CONFLICT(post_id, term_id) DO NOTHING",
        )
        .bind(post_id)
        .bind(term_id)
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn ensure_term(pool: &Pool, taxonomy: &str, name: &str, slug: &str) -> Result<i64, AppError> {
    if let Some(id) =
        sqlx::query_scalar::<_, i64>("SELECT id FROM terms WHERE taxonomy = $1 AND slug = $2")
            .bind(taxonomy)
            .bind(slug)
            .fetch_optional(pool)
            .await?
    {
        return Ok(id);
    }
    let id = sqlx::query_scalar(
        "INSERT INTO terms (taxonomy, name, slug) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(taxonomy)
    .bind(name)
    .bind(slug)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

fn split_terms(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn excerpt_from(body: &str) -> String {
    body.chars().take(180).collect()
}

fn row_to_post(row: (i64, i64, String, String, String, String, String, String)) -> Post {
    Post {
        id: row.0,
        author_id: row.1,
        post_type: row.2,
        status: row.3,
        title: row.4,
        slug: row.5,
        body_markdown: row.6,
        excerpt: row.7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
        assert_eq!(slugify("  "), "");
    }

    #[test]
    fn fts_query_quotes_tokens() {
        assert_eq!(
            fts_query("Rust OR \"draft\"").as_deref(),
            Some("\"Rust\" \"OR\" \"draft\"")
        );
        assert_eq!(fts_query("***"), None);
    }
}
