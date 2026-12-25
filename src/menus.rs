use crate::db::Pool;

use crate::error::AppError;
use crate::users::User;

const PRIMARY: &str = "primary";

#[derive(Clone, Debug, serde::Serialize)]
pub struct NavItem {
    pub id: i64,
    pub label: String,
    pub href: String,
    pub current: bool,
}

#[derive(Clone, Debug)]
pub struct MenuTarget {
    pub id: i64,
    pub title: String,
    pub post_type: String,
}

pub fn can_manage(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor")
}

pub fn fallback_nav() -> Vec<NavItem> {
    vec![NavItem {
        id: 0,
        label: "Home".into(),
        href: "/".into(),
        current: false,
    }]
}

pub async fn public_nav(pool: &Pool, current_path: &str) -> Result<Vec<NavItem>, AppError> {
    let mut items = load_items(pool, true).await?;
    if items.is_empty() {
        items = fallback_nav();
    }
    for item in &mut items {
        item.current = item.href == current_path;
    }
    Ok(items)
}

pub async fn admin_items(pool: &Pool) -> Result<Vec<NavItem>, AppError> {
    load_items(pool, false).await
}

pub async fn published_targets(pool: &Pool) -> Result<Vec<MenuTarget>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, title, post_type FROM posts
         WHERE status = 'published' AND post_type IN ('post', 'page')
         ORDER BY post_type, title",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, post_type)| MenuTarget {
            id,
            title,
            post_type,
        })
        .collect())
}

pub async fn add_item(
    pool: &Pool,
    label: &str,
    url: &str,
    post_id: Option<i64>,
) -> Result<(), AppError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(AppError::Invalid("Label is required.".into()));
    }
    if label.chars().count() > 80 {
        return Err(AppError::Invalid("Label is too long.".into()));
    }
    let menu_id = primary_id(pool).await?;
    let (url, post_id) = if let Some(post_id) = post_id {
        let exists: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM posts WHERE id = $1 AND post_type IN ('post', 'page') AND status != 'trash'",
        )
        .bind(post_id)
        .fetch_optional(pool)
        .await?;
        if exists.is_none() {
            return Err(AppError::Invalid("Choose a post or page.".into()));
        }
        (None, Some(post_id))
    } else {
        let url = url.trim();
        if !valid_url(url) {
            return Err(AppError::Invalid(
                "Use a path starting with / or an http(s) URL.".into(),
            ));
        }
        (Some(url.to_string()), None)
    };
    let position: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM menu_items WHERE menu_id = $1",
    )
    .bind(menu_id)
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "INSERT INTO menu_items (menu_id, parent_id, label, url, post_id, position)
         VALUES ($1, NULL, $2, $3, $4, $5)",
    )
    .bind(menu_id)
    .bind(label)
    .bind(url)
    .bind(post_id)
    .bind(position)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_item(pool: &Pool, id: i64) -> Result<(), AppError> {
    let menu_id = primary_id(pool).await?;
    sqlx::query("DELETE FROM menu_items WHERE id = $1 AND menu_id = $2")
        .bind(id)
        .bind(menu_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn move_item(pool: &Pool, id: i64, delta: i64) -> Result<(), AppError> {
    let items = admin_items(pool).await?;
    let Some(index) = items.iter().position(|item| item.id == id) else {
        return Err(AppError::Invalid("Missing menu item.".into()));
    };
    let swap = index as i64 + delta;
    if swap < 0 || swap >= items.len() as i64 {
        return Ok(());
    }
    let other = items[swap as usize].id;
    let menu_id = primary_id(pool).await?;
    let left: i64 =
        sqlx::query_scalar("SELECT position FROM menu_items WHERE id = $1 AND menu_id = $2")
            .bind(id)
            .bind(menu_id)
            .fetch_one(pool)
            .await?;
    let right: i64 =
        sqlx::query_scalar("SELECT position FROM menu_items WHERE id = $1 AND menu_id = $2")
            .bind(other)
            .bind(menu_id)
            .fetch_one(pool)
            .await?;
    sqlx::query("UPDATE menu_items SET position = $1 WHERE id = $2")
        .bind(right)
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("UPDATE menu_items SET position = $1 WHERE id = $2")
        .bind(left)
        .bind(other)
        .execute(pool)
        .await?;
    Ok(())
}

fn valid_url(url: &str) -> bool {
    if url.is_empty() || url.len() > 500 || url.chars().any(char::is_control) || url.contains('\\')
    {
        return false;
    }
    if url.starts_with('/') {
        return !url.starts_with("//");
    }
    url.starts_with("https://") || url.starts_with("http://")
}

async fn primary_id(pool: &Pool) -> Result<i64, AppError> {
    sqlx::query_scalar("SELECT id FROM menus WHERE slug = $1")
        .bind(PRIMARY)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Invalid("Primary menu is missing.".into()))
}

async fn load_items(pool: &Pool, public_only: bool) -> Result<Vec<NavItem>, AppError> {
    // shortcut: menus stay flat; parent_id is stored for a later nested nav
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            String,
            Option<String>,
            Option<i64>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT mi.id, mi.label, mi.url, mi.post_id, p.slug, p.status, p.post_type, p.published_at
         FROM menu_items mi
         JOIN menus m ON m.id = mi.menu_id
         LEFT JOIN posts p ON p.id = mi.post_id
         WHERE m.slug = $1
         ORDER BY mi.position, mi.id",
    )
    .bind(PRIMARY)
    .fetch_all(pool)
    .await?;
    let style = crate::settings::permalink_style(pool).await?;
    let mut items = Vec::new();
    for (id, label, url, post_id, slug, status, post_type, published_at) in rows {
        let href = if post_id.is_some() {
            match (slug, status.as_deref(), post_type) {
                (Some(slug), Some("published"), Some(post_type)) => crate::content::permalink_for(
                    &style,
                    &post_type,
                    &slug,
                    published_at.as_deref(),
                ),
                _ if public_only => continue,
                _ => String::from("#"),
            }
        } else {
            url.unwrap_or_else(|| "/".into())
        };
        items.push(NavItem {
            id,
            label,
            href,
            current: false,
        });
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_menu_urls() {
        assert!(valid_url("/about"));
        assert!(valid_url("https://example.com/x"));
        assert!(!valid_url("//evil.example"));
        assert!(!valid_url("javascript:alert(1)"));
        assert!(!valid_url(""));
    }
}
