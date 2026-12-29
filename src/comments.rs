use crate::db::Pool;

use crate::auth;
use crate::error::AppError;
use crate::users::User;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub parent_id: Option<i64>,
    pub depth: i64,
    pub post_title: String,
    pub author_name: String,
    pub author_email: String,
    pub body: String,
    pub status: String,
}

pub fn can_moderate(user: &User) -> bool {
    matches!(user.role.as_str(), "admin" | "editor")
}

pub fn validate(name: &str, email: &str, body: &str) -> Result<(), AppError> {
    let name = name.trim();
    let email = email.trim();
    let body = body.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Invalid("Enter your name.".into()));
    }
    if !email.contains('@') || email.len() > 254 {
        return Err(AppError::Invalid("Enter a valid email.".into()));
    }
    if body.is_empty() || body.chars().count() > 5000 {
        return Err(AppError::Invalid("Enter a comment.".into()));
    }
    Ok(())
}

pub async fn submit(
    pool: &Pool,
    post_id: i64,
    parent_id: Option<i64>,
    name: &str,
    email: &str,
    body: &str,
) -> Result<i64, AppError> {
    submit_with_status(pool, post_id, parent_id, name, email, body, "pending").await
}

pub async fn submit_with_status(
    pool: &Pool,
    post_id: i64,
    parent_id: Option<i64>,
    name: &str,
    email: &str,
    body: &str,
    status: &str,
) -> Result<i64, AppError> {
    validate(name, email, body)?;
    let status = if status == "approved" {
        "approved"
    } else {
        "pending"
    };
    if let Some(parent_id) = parent_id {
        let parent: Option<(i64, String)> =
            sqlx::query_as("SELECT post_id, status FROM comments WHERE id = $1")
                .bind(parent_id)
                .fetch_optional(pool)
                .await?;
        match parent {
            Some((parent_post, parent_status))
                if parent_post == post_id && parent_status == "approved" => {}
            _ => {
                return Err(AppError::Invalid(
                    "That comment cannot be replied to.".into(),
                ));
            }
        }
    }
    let created_at = auth::now_rfc3339()?;
    let id = sqlx::query_scalar(
        "INSERT INTO comments (post_id, parent_id, author_name, author_email, body, status, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(post_id)
    .bind(parent_id)
    .bind(name.trim())
    .bind(email.trim())
    .bind(body.trim())
    .bind(status)
    .bind(created_at)
    .fetch_one(pool)
    .await?;
    crate::hooks::fire(crate::hooks::Event::Comment);
    Ok(id)
}

pub async fn find_post_id(pool: &Pool, comment_id: i64) -> Result<Option<i64>, AppError> {
    Ok(
        sqlx::query_scalar("SELECT post_id FROM comments WHERE id = $1")
            .bind(comment_id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn approved_parent(pool: &Pool, post_id: i64, parent_id: i64) -> Result<bool, AppError> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM comments WHERE id = $1 AND post_id = $2 AND status = 'approved'",
    )
    .bind(parent_id)
    .bind(post_id)
    .fetch_optional(pool)
    .await?;
    Ok(found.is_some())
}

pub async fn list_approved(pool: &Pool, post_id: i64) -> Result<Vec<Comment>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, Option<i64>, String, String, String)>(
        "SELECT id, post_id, parent_id, author_name, body, status
         FROM comments
         WHERE post_id = $1 AND status = 'approved'
         ORDER BY created_at ASC, id ASC",
    )
    .bind(post_id)
    .fetch_all(pool)
    .await?;
    let comments: Vec<Comment> = rows
        .into_iter()
        .map(
            |(id, post_id, parent_id, author_name, body, status)| Comment {
                id,
                post_id,
                parent_id,
                depth: 0,
                post_title: String::new(),
                author_name,
                author_email: String::new(),
                body,
                status,
            },
        )
        .collect();
    Ok(flatten_approved(comments))
}

pub async fn pending_count(pool: &Pool) -> Result<i64, AppError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE status = 'pending'")
            .fetch_one(pool)
            .await?,
    )
}

pub async fn list_admin(pool: &Pool) -> Result<Vec<Comment>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, Option<i64>, String, String, String, String, String)>(
        "SELECT c.id, c.post_id, c.parent_id, p.title, c.author_name, c.author_email, c.body, c.status
         FROM comments c
         JOIN posts p ON p.id = c.post_id
         WHERE c.status != 'trash'
         ORDER BY c.created_at DESC, c.id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, post_id, parent_id, post_title, author_name, author_email, body, status)| {
                Comment {
                    id,
                    post_id,
                    parent_id,
                    depth: 0,
                    post_title,
                    author_name,
                    author_email,
                    body,
                    status,
                }
            },
        )
        .collect())
}

fn flatten_approved(comments: Vec<Comment>) -> Vec<Comment> {
    let mut by_parent: std::collections::HashMap<Option<i64>, Vec<Comment>> =
        std::collections::HashMap::new();
    let approved: std::collections::HashSet<i64> = comments.iter().map(|item| item.id).collect();
    for comment in comments {
        let parent = match comment.parent_id {
            Some(id) if approved.contains(&id) => Some(id),
            Some(_) => continue,
            None => None,
        };
        by_parent.entry(parent).or_default().push(comment);
    }
    let mut out = Vec::new();
    walk_comments(&mut by_parent, None, 0, &mut out);
    out
}

fn walk_comments(
    by_parent: &mut std::collections::HashMap<Option<i64>, Vec<Comment>>,
    parent: Option<i64>,
    depth: i64,
    out: &mut Vec<Comment>,
) {
    let Some(children) = by_parent.remove(&parent) else {
        return;
    };
    for mut child in children {
        let id = child.id;
        child.depth = depth;
        out.push(child);
        walk_comments(by_parent, Some(id), depth + 1, out);
    }
}

pub async fn set_status(pool: &Pool, id: i64, status: &str) -> Result<(), AppError> {
    if !matches!(status, "approved" | "spam" | "trash" | "pending") {
        return Err(AppError::Invalid("Invalid comment status.".into()));
    }
    let result = sqlx::query("UPDATE comments SET status = $1 WHERE id = $2")
        .bind(status)
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::Invalid("Missing comment.".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_comment_fields() {
        assert!(validate("", "a@b.c", "Hi").is_err());
        assert!(validate("Ada", "nope", "Hi").is_err());
        assert!(validate("Ada", "a@b.c", "  ").is_err());
        assert!(validate("Ada", "a@b.c", "Hi").is_ok());
    }
}
