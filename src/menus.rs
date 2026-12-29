use std::collections::HashMap;

use crate::db::Pool;
use crate::error::AppError;
use crate::users::User;

pub const PRIMARY: &str = "primary";
pub const FOOTER: &str = "footer";

#[derive(Clone, Debug, serde::Serialize)]
pub struct NavItem {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub parent_label: String,
    pub label: String,
    pub href: String,
    pub current: bool,
    pub children: Vec<NavItem>,
    pub submenu_html: String,
}

#[derive(Clone, Debug)]
pub struct MenuTarget {
    pub id: i64,
    pub title: String,
    pub post_type: String,
}

pub fn valid_location(location: &str) -> &'static str {
    match location {
        FOOTER => FOOTER,
        _ => PRIMARY,
    }
}

pub fn can_manage(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor")
}

pub fn fallback_nav() -> Vec<NavItem> {
    vec![NavItem {
        id: 0,
        parent_id: None,
        parent_label: String::new(),
        label: "Home".into(),
        href: "/".into(),
        current: false,
        children: Vec::new(),
        submenu_html: String::new(),
    }]
}

pub async fn public_nav(pool: &Pool, current_path: &str) -> Result<Vec<NavItem>, AppError> {
    let mut flat = load_items(pool, PRIMARY, true).await?;
    if flat.is_empty() {
        flat = fallback_nav();
    }
    for item in &mut flat {
        item.current = item.href == current_path;
    }
    Ok(build_tree(flat))
}

pub async fn footer_nav(pool: &Pool) -> Result<Vec<NavItem>, AppError> {
    let flat = load_items(pool, FOOTER, true).await?;
    Ok(build_tree(flat))
}

pub async fn admin_items(pool: &Pool, location: &str) -> Result<Vec<NavItem>, AppError> {
    let location = valid_location(location);
    let mut items = load_items(pool, location, false).await?;
    let labels: HashMap<i64, String> = items
        .iter()
        .map(|item| (item.id, item.label.clone()))
        .collect();
    for item in &mut items {
        if let Some(pid) = item.parent_id {
            item.parent_label = labels.get(&pid).cloned().unwrap_or_default();
        }
    }
    Ok(items)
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
    location: &str,
    label: &str,
    url: &str,
    post_id: Option<i64>,
    parent_id: Option<i64>,
) -> Result<(), AppError> {
    let label = label.trim();
    if label.is_empty() {
        return Err(AppError::Invalid("Label is required.".into()));
    }
    if label.chars().count() > 80 {
        return Err(AppError::Invalid("Label is too long.".into()));
    }
    let location = valid_location(location);
    let menu_id = ensure_menu(pool, location).await?;
    let parent_id = if let Some(pid) = parent_id.filter(|id| *id > 0) {
        let mut depth = 0usize;
        let mut cursor = Some(pid);
        while let Some(curr) = cursor {
            let found: Option<(Option<i64>,)> =
                sqlx::query_as("SELECT parent_id FROM menu_items WHERE id = $1 AND menu_id = $2")
                    .bind(curr)
                    .bind(menu_id)
                    .fetch_optional(pool)
                    .await?;
            let Some((next_parent,)) = found else {
                return Err(AppError::Invalid(
                    "Choose an existing item in this menu as parent.".into(),
                ));
            };
            depth += 1;
            if depth > 4 {
                return Err(AppError::Invalid(
                    "Menus can be nested up to 4 levels deep.".into(),
                ));
            }
            cursor = next_parent;
        }
        Some(pid)
    } else {
        None
    };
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
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(menu_id)
    .bind(parent_id)
    .bind(label)
    .bind(url)
    .bind(post_id)
    .bind(position)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_item(pool: &Pool, location: &str, id: i64) -> Result<(), AppError> {
    let menu_id = ensure_menu(pool, valid_location(location)).await?;
    sqlx::query("UPDATE menu_items SET parent_id = NULL WHERE parent_id = $1 AND menu_id = $2")
        .bind(id)
        .bind(menu_id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM menu_items WHERE id = $1 AND menu_id = $2")
        .bind(id)
        .bind(menu_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn move_item(pool: &Pool, location: &str, id: i64, delta: i64) -> Result<(), AppError> {
    let location = valid_location(location);
    let items = admin_items(pool, location).await?;
    let Some(index) = items.iter().position(|item| item.id == id) else {
        return Err(AppError::Invalid("Missing menu item.".into()));
    };
    let swap = index as i64 + delta;
    if swap < 0 || swap >= items.len() as i64 {
        return Ok(());
    }
    let other = items[swap as usize].id;
    let menu_id = ensure_menu(pool, location).await?;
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

fn build_tree(items: Vec<NavItem>) -> Vec<NavItem> {
    let ids: std::collections::HashSet<i64> = items.iter().map(|i| i.id).collect();
    let mut children_by_parent: HashMap<Option<i64>, Vec<NavItem>> = HashMap::new();
    for item in items {
        let parent = item
            .parent_id
            .filter(|pid| ids.contains(pid) && *pid != item.id);
        children_by_parent.entry(parent).or_default().push(item);
    }
    attach_children(&mut children_by_parent, None, 0)
}

fn attach_children(
    by_parent: &mut HashMap<Option<i64>, Vec<NavItem>>,
    parent: Option<i64>,
    depth: usize,
) -> Vec<NavItem> {
    if depth > 5 {
        return Vec::new();
    }
    let Some(mut nodes) = by_parent.remove(&parent) else {
        return Vec::new();
    };
    for node in &mut nodes {
        node.children = attach_children(by_parent, Some(node.id), depth + 1);
        node.submenu_html = render_submenu_html(&node.children);
    }
    nodes
}

fn render_submenu_html(children: &[NavItem]) -> String {
    if children.is_empty() {
        return String::new();
    }
    let mut out = String::from(r#"<ul class="submenu" role="list">"#);
    for child in children {
        let has_sub = !child.submenu_html.is_empty();
        if has_sub {
            out.push_str(r#"<li class="has-submenu">"#);
        } else {
            out.push_str("<li>");
        }
        out.push_str(r#"<a href=""#);
        out.push_str(&escape_html(&child.href));
        out.push('"');
        if child.current {
            out.push_str(r#" aria-current="page""#);
        }
        out.push('>');
        out.push_str(&escape_html(&child.label));
        out.push_str("</a>");
        out.push_str(&child.submenu_html);
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    out
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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

async fn ensure_menu(pool: &Pool, slug: &str) -> Result<i64, AppError> {
    if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM menus WHERE slug = $1")
        .bind(slug)
        .fetch_optional(pool)
        .await?
    {
        return Ok(id);
    }
    let name = if slug == FOOTER { "Footer" } else { "Primary" };
    sqlx::query("INSERT INTO menus (slug, name) VALUES ($1, $2) ON CONFLICT(slug) DO NOTHING")
        .bind(slug)
        .bind(name)
        .execute(pool)
        .await?;
    sqlx::query_scalar("SELECT id FROM menus WHERE slug = $1")
        .bind(slug)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Invalid("Menu is missing.".into()))
}

async fn load_items(
    pool: &Pool,
    location: &str,
    public_only: bool,
) -> Result<Vec<NavItem>, AppError> {
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            String,
            Option<String>,
            Option<i64>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT mi.id, mi.parent_id, mi.label, mi.url, mi.post_id, p.slug, p.status, p.post_type, p.published_at
         FROM menu_items mi
         JOIN menus m ON m.id = mi.menu_id
         LEFT JOIN posts p ON p.id = mi.post_id
         WHERE m.slug = $1
         ORDER BY mi.position, mi.id",
    )
    .bind(location)
    .fetch_all(pool)
    .await?;
    let style = crate::settings::permalink_style(pool).await?;
    let mut items = Vec::new();
    for (id, parent_id, label, url, post_id, slug, status, post_type, published_at) in rows {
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
            parent_id,
            parent_label: String::new(),
            label,
            href,
            current: false,
            children: Vec::new(),
            submenu_html: String::new(),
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
