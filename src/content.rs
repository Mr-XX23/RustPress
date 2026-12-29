use crate::db::Pool;

use crate::auth;
use crate::error::AppError;
use crate::users::User;

const RESERVED_SLUGS: &[&str] = &[
    "admin", "setup", "register", "search", "category", "tag", "author", "page", "feed", "uploads",
    "static", "post", "wp-json", "sitemap", "oembed", "visual", "robots",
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
    pub featured_media_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub menu_order: i64,
    pub sticky: bool,
    pub comments_open: bool,
    pub password_hash: Option<String>,
    pub published_at: Option<String>,
}

impl Post {
    pub fn password_protected(&self) -> bool {
        self.password_hash
            .as_ref()
            .is_some_and(|hash| !hash.is_empty())
    }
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

pub struct DashboardItem {
    pub title: String,
    pub status: String,
    pub kind: String,
    pub href: String,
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

pub async fn dashboard_recent(
    pool: &Pool,
    author_id: Option<i64>,
    include_pages: bool,
) -> Result<Vec<DashboardItem>, AppError> {
    let rows = if let Some(author_id) = author_id {
        sqlx::query_as::<_, (i64, String, String, String)>(
            "SELECT id, post_type, status, title FROM posts
             WHERE status != 'trash' AND author_id = $1
             ORDER BY updated_at DESC, id DESC
             LIMIT 8",
        )
        .bind(author_id)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, (i64, String, String, String)>(
            "SELECT id, post_type, status, title FROM posts
             WHERE status != 'trash'
             ORDER BY updated_at DESC, id DESC
             LIMIT 8",
        )
        .fetch_all(pool)
        .await?
    };

    let mut items = Vec::new();
    for (id, post_type, status, title) in rows {
        if post_type == "page" && !include_pages {
            continue;
        }
        let (kind, href) = match post_type.as_str() {
            "page" => ("Page".to_string(), format!("/admin/pages/{id}")),
            "post" => ("Post".to_string(), format!("/admin/posts/{id}")),
            other => (other.to_string(), format!("/admin/types/{other}/{id}")),
        };
        let title = if title.trim().is_empty() {
            "Untitled".to_string()
        } else {
            title
        };
        items.push(DashboardItem {
            title,
            status,
            kind,
            href,
        });
    }
    Ok(items)
}

pub async fn list_admin(
    pool: &Pool,
    post_type: &str,
    author_id: Option<i64>,
) -> Result<Vec<Post>, AppError> {
    let rows = if let Some(author_id) = author_id {
        sqlx::query_as::<_, PostRow>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
             FROM posts WHERE post_type = $1 AND author_id = $2
             ORDER BY CASE WHEN $1 = 'page' THEN menu_order ELSE 0 END, updated_at DESC",
        )
        .bind(post_type)
        .bind(author_id)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, PostRow>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
             FROM posts WHERE post_type = $1
             ORDER BY CASE WHEN $1 = 'page' THEN menu_order ELSE 0 END, updated_at DESC",
        )
        .bind(post_type)
        .fetch_all(pool)
        .await?
    };
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn count_published_posts(pool: &Pool) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM posts WHERE post_type = 'post' AND status = 'published'",
    )
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn list_published_posts(pool: &Pool, limit: i64) -> Result<Vec<Post>, AppError> {
    list_published_posts_page(pool, limit, 0).await
}

pub async fn list_published_posts_page(
    pool: &Pool,
    limit: i64,
    offset: i64,
) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts
         WHERE post_type = 'post' AND status = 'published'
         ORDER BY sticky DESC, published_at DESC
         LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn list_published(pool: &Pool, post_type: &str) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts
         WHERE post_type = $1 AND status = 'published'
         ORDER BY published_at DESC",
    )
    .bind(post_type)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn find_published_post(pool: &Pool, slug: &str) -> Result<Option<Post>, AppError> {
    let row = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts
         WHERE slug = $1 AND post_type = 'post' AND status = 'published'
         LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_post))
}

pub async fn find_published(pool: &Pool, slug: &str) -> Result<Option<Post>, AppError> {
    let row = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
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
    let row = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_post))
}

#[derive(Clone, Debug, serde::Serialize)]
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
    pub excerpt_input: &'a str,
    pub status: &'a str,
    pub scheduled_at: &'a str,
    pub categories: &'a str,
    pub tags: &'a str,
    pub featured_media_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub menu_order: i64,
    pub sticky: bool,
    pub comments_open: bool,
    pub password: Option<String>,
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
        excerpt_input,
        status,
        scheduled_at: scheduled_input,
        categories,
        tags,
        featured_media_id,
        parent_id,
        menu_order,
        sticky,
        comments_open,
        password,
    } = input;
    let featured_media_id = checked_featured_image(pool, featured_media_id).await?;
    let parent_id = checked_parent(pool, post_type, existing_id, parent_id).await?;
    let sticky = post_type == "post" && sticky;
    let password_hash = next_password_hash(pool, existing_id, password).await?;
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
    let excerpt = if excerpt_input.trim().is_empty() {
        excerpt_from(body_markdown)
    } else {
        excerpt_input.trim().chars().take(500).collect()
    };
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
             published_at = $6, scheduled_at = $7, updated_at = $8, featured_media_id = $9,
             parent_id = $10, menu_order = $11, sticky = $12, comments_open = $13,
             password_hash = $14, status_before_trash = NULL WHERE id = $15",
        )
        .bind(title.trim())
        .bind(&slug)
        .bind(body_markdown)
        .bind(&excerpt)
        .bind(status)
        .bind(published_at)
        .bind(&scheduled_at)
        .bind(&now)
        .bind(featured_media_id)
        .bind(parent_id)
        .bind(menu_order)
        .bind(if sticky { 1 } else { 0 })
        .bind(if comments_open { 1 } else { 0 })
        .bind(&password_hash)
        .bind(id)
        .execute(pool)
        .await?;
        sync_terms(pool, id, post_type, categories, tags).await?;
        if status == "published" {
            crate::hooks::fire(crate::hooks::Event::Publish);
            let payload = serde_json::json!({
                "event": "publish",
                "id": id,
                "post_type": post_type,
                "slug": slug,
                "title": title.trim(),
            })
            .to_string();
            crate::plugins::run_event_with_payload(
                pool,
                data_dir,
                crate::hooks::Event::Publish,
                &payload,
            )
            .await?;
        }
        Ok(id)
    } else {
        let id = sqlx::query_scalar(
            "INSERT INTO posts (author_id, post_type, status, title, slug, body_markdown, excerpt,
             published_at, scheduled_at, created_at, updated_at, featured_media_id, parent_id, menu_order,
             sticky, comments_open, password_hash)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) RETURNING id",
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
        .bind(featured_media_id)
        .bind(parent_id)
        .bind(menu_order)
        .bind(if sticky { 1 } else { 0 })
        .bind(if comments_open { 1 } else { 0 })
        .bind(&password_hash)
        .fetch_one(pool)
        .await?;
        sync_terms(pool, id, post_type, categories, tags).await?;
        if status == "published" {
            crate::hooks::fire(crate::hooks::Event::Publish);
            let payload = serde_json::json!({
                "event": "publish",
                "id": id,
                "post_type": post_type,
                "slug": slug,
                "title": title.trim(),
            })
            .to_string();
            crate::plugins::run_event_with_payload(
                pool,
                data_dir,
                crate::hooks::Event::Publish,
                &payload,
            )
            .await?;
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

pub async fn move_to_trash(pool: &Pool, id: i64) -> Result<(), AppError> {
    let now = auth::now_rfc3339()?;
    sqlx::query(
        "UPDATE posts SET
            status_before_trash = CASE WHEN status = 'trash' THEN status_before_trash ELSE status END,
            status = 'trash',
            updated_at = $1
         WHERE id = $2 AND status != 'trash'",
    )
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn restore_from_trash(pool: &Pool, id: i64) -> Result<(), AppError> {
    let Some(post) = find_by_id(pool, id).await? else {
        return Ok(());
    };
    if post.status != "trash" {
        return Ok(());
    }
    let previous: Option<String> =
        sqlx::query_scalar("SELECT status_before_trash FROM posts WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await?;
    let status = match previous.as_deref() {
        Some("draft" | "pending" | "published" | "private" | "scheduled") => previous.unwrap(),
        _ => "draft".into(),
    };
    let slug = unique_slug(pool, &post.post_type, &post.slug, Some(id)).await?;
    let now = auth::now_rfc3339()?;
    let published_at = if status == "published" {
        current_published_at(pool, id).await?.or(Some(now.clone()))
    } else {
        None
    };
    sqlx::query(
        "UPDATE posts SET status = $1, slug = $2, published_at = $3, status_before_trash = NULL, updated_at = $4
         WHERE id = $5 AND status = 'trash'",
    )
    .bind(&status)
    .bind(&slug)
    .bind(published_at)
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_permanently(pool: &Pool, id: i64) -> Result<bool, AppError> {
    let Some(post) = find_by_id(pool, id).await? else {
        return Ok(false);
    };
    if post.status != "trash" {
        return Ok(false);
    }
    sqlx::query("DELETE FROM post_terms WHERE post_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM revisions WHERE post_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM comments WHERE post_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM post_meta WHERE post_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM menu_items WHERE post_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    let deleted = sqlx::query("DELETE FROM posts WHERE id = $1 AND status = 'trash'")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(deleted.rows_affected() > 0)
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

pub struct ListedTerm {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub count: i64,
}

pub async fn list_terms(pool: &Pool, taxonomy: &str) -> Result<Vec<ListedTerm>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String, i64)>(
        "SELECT t.id, t.name, t.slug,
                (SELECT COUNT(*) FROM post_terms pt
                 JOIN posts p ON p.id = pt.post_id
                 WHERE pt.term_id = t.id AND p.post_type = 'post' AND p.status = 'published')
         FROM terms t
         WHERE t.taxonomy = $1
         ORDER BY t.name",
    )
    .bind(taxonomy)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, slug, count)| ListedTerm {
            id,
            name,
            slug,
            count,
        })
        .collect())
}

pub async fn term_ids(pool: &Pool, post_id: i64, taxonomy: &str) -> Result<Vec<i64>, AppError> {
    let ids = sqlx::query_scalar::<_, i64>(
        "SELECT t.id
         FROM terms t
         JOIN post_terms pt ON pt.term_id = t.id
         WHERE pt.post_id = $1 AND t.taxonomy = $2
         ORDER BY t.name",
    )
    .bind(post_id)
    .bind(taxonomy)
    .fetch_all(pool)
    .await?;
    Ok(ids)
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

pub async fn find_term_by_id(
    pool: &Pool,
    id: i64,
    taxonomy: &str,
) -> Result<Option<ListedTerm>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, i64)>(
        "SELECT t.id, t.name, t.slug,
                (SELECT COUNT(*) FROM post_terms pt
                 JOIN posts p ON p.id = pt.post_id
                 WHERE pt.term_id = t.id AND p.post_type = 'post' AND p.status = 'published')
         FROM terms t
         WHERE t.id = $1 AND t.taxonomy = $2",
    )
    .bind(id)
    .bind(taxonomy)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, name, slug, count)| ListedTerm {
        id,
        name,
        slug,
        count,
    }))
}

pub async fn create_term(
    pool: &Pool,
    taxonomy: &str,
    name: &str,
    slug_input: &str,
) -> Result<i64, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Invalid("Enter a name (1–80 characters).".into()));
    }
    let slug = slugify(if slug_input.trim().is_empty() {
        name
    } else {
        slug_input
    });
    if slug.is_empty() || slug.len() > 80 {
        return Err(AppError::Invalid("Choose a valid slug.".into()));
    }
    let result = sqlx::query_scalar(
        "INSERT INTO terms (taxonomy, name, slug) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(taxonomy)
    .bind(name)
    .bind(&slug)
    .fetch_one(pool)
    .await;
    match result {
        Ok(id) => Ok(id),
        Err(err) if crate::db::unique_violation(&err) => {
            Err(AppError::Invalid("That slug already exists.".into()))
        }
        Err(err) => Err(err.into()),
    }
}

pub async fn update_term(
    pool: &Pool,
    id: i64,
    taxonomy: &str,
    name: &str,
    slug_input: &str,
) -> Result<(), AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Invalid("Enter a name (1–80 characters).".into()));
    }
    let slug = slugify(if slug_input.trim().is_empty() {
        name
    } else {
        slug_input
    });
    if slug.is_empty() || slug.len() > 80 {
        return Err(AppError::Invalid("Choose a valid slug.".into()));
    }
    let result =
        sqlx::query("UPDATE terms SET name = $1, slug = $2 WHERE id = $3 AND taxonomy = $4")
            .bind(name)
            .bind(&slug)
            .bind(id)
            .bind(taxonomy)
            .execute(pool)
            .await;
    match result {
        Ok(done) if done.rows_affected() > 0 => Ok(()),
        Ok(_) => Err(AppError::Invalid("Missing term.".into())),
        Err(err) if crate::db::unique_violation(&err) => {
            Err(AppError::Invalid("That slug already exists.".into()))
        }
        Err(err) => Err(err.into()),
    }
}

pub async fn delete_term(pool: &Pool, id: i64, taxonomy: &str) -> Result<(), AppError> {
    sqlx::query(
        "DELETE FROM post_terms WHERE term_id IN (SELECT id FROM terms WHERE id = $1 AND taxonomy = $2)",
    )
    .bind(id)
    .bind(taxonomy)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM terms WHERE id = $1 AND taxonomy = $2")
        .bind(id)
        .bind(taxonomy)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn count_published_for_term(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM posts p
         JOIN post_terms pt ON pt.post_id = p.id
         JOIN terms t ON t.id = pt.term_id
         WHERE t.taxonomy = $1 AND t.slug = $2 AND p.post_type = 'post' AND p.status = 'published'",
    )
    .bind(taxonomy)
    .bind(slug)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn list_published_for_term(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
) -> Result<Vec<Post>, AppError> {
    list_published_for_term_page(pool, taxonomy, slug, 1000, 0).await
}

pub async fn list_published_for_term_page(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT p.id, p.author_id, p.post_type, p.status, p.title, p.slug, p.body_markdown, p.excerpt, p.featured_media_id, p.parent_id, p.menu_order, p.sticky, p.comments_open, p.password_hash, p.published_at
         FROM posts p
         JOIN post_terms pt ON pt.post_id = p.id
         JOIN terms t ON t.id = pt.term_id
         WHERE t.taxonomy = $1 AND t.slug = $2 AND p.post_type = 'post' AND p.status = 'published'
         ORDER BY p.published_at DESC
         LIMIT $3 OFFSET $4",
    )
    .bind(taxonomy)
    .bind(slug)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn count_published_for_author(pool: &Pool, author_id: i64) -> Result<i64, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM posts
         WHERE author_id = $1 AND post_type = 'post' AND status = 'published'",
    )
    .bind(author_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn list_published_for_author_page(
    pool: &Pool,
    author_id: i64,
    limit: i64,
    offset: i64,
) -> Result<Vec<Post>, AppError> {
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts
         WHERE author_id = $1 AND post_type = 'post' AND status = 'published'
         ORDER BY published_at DESC
         LIMIT $2 OFFSET $3",
    )
    .bind(author_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_post).collect())
}

pub async fn count_published_for_date(pool: &Pool, prefix: &str) -> Result<i64, AppError> {
    let pattern = format!("{prefix}%");
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM posts
         WHERE post_type = 'post' AND status = 'published' AND published_at LIKE $1",
    )
    .bind(pattern)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn list_published_for_date_page(
    pool: &Pool,
    prefix: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<Post>, AppError> {
    let pattern = format!("{prefix}%");
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
         FROM posts
         WHERE post_type = 'post' AND status = 'published' AND published_at LIKE $1
         ORDER BY published_at DESC
         LIMIT $2 OFFSET $3",
    )
    .bind(pattern)
    .bind(limit)
    .bind(offset)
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
        let rows = sqlx::query_as::<_, PostRow>(
            "SELECT id, author_id, post_type, status, title, slug, body_markdown, excerpt, featured_media_id, parent_id, menu_order, sticky, comments_open, password_hash, published_at
             FROM posts
             WHERE post_type = 'post' AND status = 'published'
               AND (password_hash IS NULL OR password_hash = '')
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
    let rows = sqlx::query_as::<_, PostRow>(
        "SELECT p.id, p.author_id, p.post_type, p.status, p.title, p.slug, p.body_markdown, p.excerpt, p.featured_media_id, p.parent_id, p.menu_order, p.sticky, p.comments_open, p.password_hash, p.published_at
         FROM posts_fts
         JOIN posts p ON p.id = posts_fts.rowid
         WHERE posts_fts MATCH $1
           AND p.post_type = 'post' AND p.status = 'published'
           AND (p.password_hash IS NULL OR p.password_hash = '')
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
    pub path: String,
}

pub async fn list_feed_posts(
    pool: &Pool,
    limit: i64,
    permalink_style: &str,
) -> Result<Vec<FeedPost>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, Option<String>, Option<String>)>(
        "SELECT title, slug, excerpt, published_at, password_hash
         FROM posts
         WHERE post_type = 'post' AND status = 'published'
         ORDER BY published_at DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| row_to_feed(row, permalink_style))
        .collect())
}

pub async fn list_feed_for_term(
    pool: &Pool,
    taxonomy: &str,
    slug: &str,
    permalink_style: &str,
) -> Result<Vec<FeedPost>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String, Option<String>, Option<String>)>(
        "SELECT p.title, p.slug, p.excerpt, p.published_at, p.password_hash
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
    Ok(rows
        .into_iter()
        .map(|row| row_to_feed(row, permalink_style))
        .collect())
}

fn row_to_feed(
    row: (String, String, String, Option<String>, Option<String>),
    permalink_style: &str,
) -> FeedPost {
    let protected = row.4.as_ref().is_some_and(|hash| !hash.is_empty());
    let published_at = row.3.clone().unwrap_or_default();
    let path = permalink_for(permalink_style, "post", &row.1, row.3.as_deref());
    FeedPost {
        title: row.0,
        slug: row.1,
        excerpt: if protected {
            "This post is password protected.".into()
        } else {
            row.2
        },
        published_at,
        path,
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

type PostRow = (
    i64,
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<i64>,
    Option<i64>,
    i64,
    i64,
    i64,
    Option<String>,
    Option<String>,
);

fn row_to_post(row: PostRow) -> Post {
    Post {
        id: row.0,
        author_id: row.1,
        post_type: row.2,
        status: row.3,
        title: row.4,
        slug: row.5,
        body_markdown: row.6,
        excerpt: row.7,
        featured_media_id: row.8,
        parent_id: row.9,
        menu_order: row.10,
        sticky: row.11 != 0,
        comments_open: row.12 != 0,
        password_hash: row.13.filter(|hash| !hash.is_empty()),
        published_at: row.14,
    }
}

async fn checked_featured_image(
    pool: &Pool,
    featured_media_id: Option<i64>,
) -> Result<Option<i64>, AppError> {
    let Some(id) = featured_media_id.filter(|id| *id > 0) else {
        return Ok(None);
    };
    let Some(item) = crate::media::find_by_id(pool, id).await? else {
        return Err(AppError::Invalid(
            "Choose an image from the media library.".into(),
        ));
    };
    if !item.is_image() {
        return Err(AppError::Invalid("Featured image must be an image.".into()));
    }
    Ok(Some(id))
}

async fn checked_parent(
    pool: &Pool,
    post_type: &str,
    existing_id: Option<i64>,
    parent_id: Option<i64>,
) -> Result<Option<i64>, AppError> {
    if post_type != "page" {
        return Ok(None);
    }
    let Some(parent_id) = parent_id.filter(|id| *id > 0) else {
        return Ok(None);
    };
    if existing_id == Some(parent_id) {
        return Err(AppError::Invalid("A page cannot be its own parent.".into()));
    }
    let Some(parent) = find_by_id(pool, parent_id).await? else {
        return Err(AppError::Invalid(
            "Choose an existing page as the parent.".into(),
        ));
    };
    if parent.post_type != "page" || parent.status == "trash" {
        return Err(AppError::Invalid(
            "Choose an existing page as the parent.".into(),
        ));
    }
    let mut walk = parent.parent_id;
    let mut hops = 0;
    while let Some(id) = walk {
        if existing_id == Some(id) || hops > 32 {
            return Err(AppError::Invalid("That parent would make a loop.".into()));
        }
        walk = find_by_id(pool, id).await?.and_then(|page| page.parent_id);
        hops += 1;
    }
    Ok(Some(parent_id))
}

pub async fn parent_title(pool: &Pool, parent_id: Option<i64>) -> Result<String, AppError> {
    let Some(parent_id) = parent_id else {
        return Ok(String::new());
    };
    Ok(find_by_id(pool, parent_id)
        .await?
        .map(|page| page.title)
        .unwrap_or_default())
}

pub fn parse_optional_id(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() || raw == "0" {
        None
    } else {
        raw.parse().ok()
    }
}

pub fn parse_menu_order(raw: &str) -> Result<i64, AppError> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(0);
    }
    raw.parse()
        .map_err(|_| AppError::Invalid("Menu order must be a number.".into()))
}

pub fn permalink(style: &str, post: &Post) -> String {
    permalink_for(
        style,
        &post.post_type,
        &post.slug,
        post.published_at.as_deref(),
    )
}

pub fn permalink_for(
    style: &str,
    post_type: &str,
    slug: &str,
    published_at: Option<&str>,
) -> String {
    if post_type != "post" {
        return format!("/{slug}");
    }
    match style {
        "post" => format!("/post/{slug}"),
        "date" => date_permalink(published_at, slug).unwrap_or_else(|| format!("/{slug}")),
        _ => format!("/{slug}"),
    }
}

fn date_permalink(published_at: Option<&str>, slug: &str) -> Option<String> {
    let published_at = published_at?;
    let when =
        time::OffsetDateTime::parse(published_at, &time::format_description::well_known::Rfc3339)
            .ok()?;
    Some(format!(
        "/{:04}/{:02}/{:02}/{slug}",
        when.year(),
        u8::from(when.month()),
        when.day()
    ))
}

async fn next_password_hash(
    pool: &Pool,
    existing_id: Option<i64>,
    password: Option<String>,
) -> Result<Option<String>, AppError> {
    match password {
        None => {
            if let Some(id) = existing_id {
                Ok(find_by_id(pool, id)
                    .await?
                    .and_then(|post| post.password_hash))
            } else {
                Ok(None)
            }
        }
        Some(password) if password.trim().is_empty() => Ok(None),
        Some(password) => {
            if password.chars().count() > 200 {
                return Err(AppError::Invalid(
                    "Post password must be 200 characters or fewer.".into(),
                ));
            }
            Ok(Some(crate::auth::hash_password(password.trim())?))
        }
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
