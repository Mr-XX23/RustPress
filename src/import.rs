use crate::db::Pool;

use crate::auth;
use crate::content::{self, SaveInput};
use crate::error::AppError;
use crate::settings;
use crate::users;

pub const MAX_WXR_BYTES: usize = 8 * 1024 * 1024;

pub struct ImportSummary {
    pub users: usize,
    pub posts: usize,
    pub pages: usize,
    pub terms: usize,
}

pub async fn export_wxr(pool: &Pool) -> Result<String, AppError> {
    let site = settings::load(pool).await?;
    let accounts = users::list_accounts(pool).await?;
    let terms = list_terms(pool).await?;
    let mut posts = content::list_admin(pool, "post", None).await?;
    posts.extend(content::list_admin(pool, "page", None).await?);

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\"\n\
         xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"\n\
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\
         xmlns:wp=\"http://wordpress.org/export/1.2/\">\n\
         <channel>\n",
    );
    out.push_str(&format!("<title>{}</title>\n", xml_text(&site.title)));
    for account in &accounts {
        out.push_str("<wp:author>");
        out.push_str(&format!("<wp:author_id>{}</wp:author_id>", account.id));
        out.push_str(&format!(
            "<wp:author_login>{}</wp:author_login>",
            xml_text(&account.login)
        ));
        out.push_str(&format!(
            "<wp:author_email>{}</wp:author_email>",
            xml_text(&account.email)
        ));
        out.push_str(&format!(
            "<wp:author_display_name>{}</wp:author_display_name>",
            xml_text(&account.display_name)
        ));
        out.push_str("</wp:author>\n");
    }
    for (taxonomy, name, slug) in &terms {
        if taxonomy == "category" {
            out.push_str("<wp:category>");
            out.push_str(&format!(
                "<wp:category_nicename>{}</wp:category_nicename>",
                xml_text(slug)
            ));
            out.push_str(&format!("<wp:cat_name>{}</wp:cat_name>", cdata(name)));
            out.push_str("</wp:category>\n");
        } else if taxonomy == "tag" {
            out.push_str("<wp:tag>");
            out.push_str(&format!("<wp:tag_slug>{}</wp:tag_slug>", xml_text(slug)));
            out.push_str(&format!("<wp:tag_name>{}</wp:tag_name>", cdata(name)));
            out.push_str("</wp:tag>\n");
        }
    }
    for post in posts {
        let author = accounts
            .iter()
            .find(|account| account.id == post.author_id)
            .map(|account| account.login.as_str())
            .unwrap_or("admin");
        out.push_str("<item>");
        out.push_str(&format!("<title>{}</title>", cdata(&post.title)));
        out.push_str(&format!("<dc:creator>{}</dc:creator>", cdata(author)));
        out.push_str(&format!(
            "<content:encoded>{}</content:encoded>",
            cdata(&post.body_markdown)
        ));
        out.push_str(&format!("<wp:post_id>{}</wp:post_id>", post.id));
        out.push_str(&format!(
            "<wp:post_name>{}</wp:post_name>",
            xml_text(&post.slug)
        ));
        out.push_str(&format!(
            "<wp:status>{}</wp:status>",
            xml_text(wxr_status(&post.status))
        ));
        out.push_str(&format!(
            "<wp:post_type>{}</wp:post_type>",
            xml_text(&post.post_type)
        ));
        if post.post_type == "post" {
            for term in content::terms_for_post(pool, post.id, "category").await? {
                out.push_str(&format!(
                    "<category domain=\"category\" nicename=\"{}\">{}</category>",
                    xml_attr(&term.slug),
                    cdata(&term.name)
                ));
            }
            for term in content::terms_for_post(pool, post.id, "tag").await? {
                out.push_str(&format!(
                    "<category domain=\"post_tag\" nicename=\"{}\">{}</category>",
                    xml_attr(&term.slug),
                    cdata(&term.name)
                ));
            }
        }
        out.push_str("</item>\n");
    }
    out.push_str("</channel>\n</rss>\n");
    Ok(out)
}

pub async fn import_wxr(
    pool: &Pool,
    data_dir: &std::path::Path,
    importer_id: i64,
    xml: &str,
) -> Result<ImportSummary, AppError> {
    if xml.len() > MAX_WXR_BYTES {
        return Err(AppError::Invalid("That WXR file is too large.".into()));
    }
    if !xml.contains("<rss") && !xml.contains("<channel") {
        return Err(AppError::Invalid("Upload a WordPress WXR file.".into()));
    }

    let mut summary = ImportSummary {
        users: 0,
        posts: 0,
        pages: 0,
        terms: 0,
    };
    let mut author_ids = std::collections::HashMap::new();

    for block in blocks(xml, "wp:author") {
        let login = sanitize_login(&tag_text(&block, "wp:author_login"));
        let email = tag_text(&block, "wp:author_email");
        if login.is_empty() {
            continue;
        }
        if let Some((user, _)) = users::find_by_login(pool, &login).await? {
            author_ids.insert(login, user.id);
            continue;
        }
        let email = if email.contains('@') {
            email
        } else {
            format!("{login}@imported.invalid")
        };
        let password = auth::random_token()?;
        match users::create_account(pool, &login, &email, &password, "author").await {
            Ok(id) => {
                author_ids.insert(login, id);
                summary.users += 1;
            }
            Err(AppError::Invalid(_)) => {
                if let Some((user, _)) = users::find_by_login(pool, &login).await? {
                    author_ids.insert(login, user.id);
                }
            }
            Err(err) => return Err(err),
        }
    }

    for block in blocks(xml, "wp:category") {
        let name = tag_text(&block, "wp:cat_name");
        if name.is_empty() {
            continue;
        }
        ensure_named_term(pool, "category", &name).await?;
        summary.terms += 1;
    }
    for block in blocks(xml, "wp:tag") {
        let name = tag_text(&block, "wp:tag_name");
        if name.is_empty() {
            continue;
        }
        ensure_named_term(pool, "tag", &name).await?;
        summary.terms += 1;
    }

    for item in blocks(xml, "item") {
        let post_type = match tag_text(&item, "wp:post_type").as_str() {
            "page" => "page",
            "post" | "" => "post",
            _ => continue,
        };
        let title = tag_text(&item, "title");
        if title.trim().is_empty() {
            continue;
        }
        let creator = sanitize_login(&tag_text(&item, "dc:creator"));
        let author_id = author_ids.get(&creator).copied().unwrap_or(importer_id);
        let status = rust_status(&tag_text(&item, "wp:status"));
        let body = imported_body(&tag_text(&item, "content:encoded"));
        let slug = tag_text(&item, "wp:post_name");
        let (categories, tags) = item_terms(&item);
        content::save(
            pool,
            data_dir,
            SaveInput {
                existing_id: None,
                author_id,
                post_type,
                title: &title,
                slug_input: &slug,
                body_markdown: &body,
                excerpt_input: "",
                status,
                scheduled_at: "",
                categories: &categories,
                tags: &tags,
                featured_media_id: None,
                parent_id: None,
                menu_order: 0,
                sticky: false,
                comments_open: true,
                password: None,
            },
        )
        .await?;
        if post_type == "page" {
            summary.pages += 1;
        } else {
            summary.posts += 1;
        }
    }
    Ok(summary)
}

async fn ensure_named_term(pool: &Pool, taxonomy: &str, name: &str) -> Result<(), AppError> {
    let slug = content::slugify(name);
    if slug.is_empty() {
        return Ok(());
    }
    if content::find_term(pool, taxonomy, &slug).await?.is_some() {
        return Ok(());
    }
    sqlx::query("INSERT INTO terms (taxonomy, name, slug) VALUES ($1, $2, $3)")
        .bind(taxonomy)
        .bind(name)
        .bind(slug)
        .execute(pool)
        .await?;
    Ok(())
}

async fn list_terms(pool: &Pool) -> Result<Vec<(String, String, String)>, AppError> {
    let rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT taxonomy, name, slug FROM terms ORDER BY taxonomy, name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

fn item_terms(item: &str) -> (String, String) {
    let mut categories = Vec::new();
    let mut tags = Vec::new();
    let mut rest = item;
    while let Some(start) = rest.find("<category") {
        let after = &rest[start..];
        let Some(end) = after.find("</category>") else {
            break;
        };
        let block = &after[..end];
        let name = inner_text(block);
        if block.contains("domain=\"post_tag\"") || block.contains("domain='post_tag'") {
            if !name.is_empty() {
                tags.push(name);
            }
        } else if !name.is_empty() {
            categories.push(name);
        }
        rest = &after[end + "</category>".len()..];
    }
    (categories.join(", "), tags.join(", "))
}

fn imported_body(raw: &str) -> String {
    if !raw.contains('<') {
        return raw.to_string();
    }
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for next in chars.by_ref() {
                if next == '>' {
                    break;
                }
                tag.push(next);
            }
            let name = tag
                .trim_start_matches('/')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "p" | "div" | "br" | "h1" | "h2" | "h3" | "li" | "tr"
            ) {
                out.push('\n');
            }
        } else {
            out.push(ch);
        }
    }
    decode_entities(out.trim())
}

fn blocks(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start..];
        let Some(end) = after.find(&close) else {
            break;
        };
        out.push(after[..end].to_string());
        rest = &after[end + close.len()..];
    }
    out
}

fn tag_text(block: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let Some(start) = block.find(&open) else {
        return String::new();
    };
    let after = &block[start..];
    let Some(gt) = after.find('>') else {
        return String::new();
    };
    let inner = &after[gt + 1..];
    let Some(end) = inner.find(&close) else {
        return String::new();
    };
    decode_entities(strip_cdata(&inner[..end]).trim())
}

fn inner_text(block: &str) -> String {
    let Some(gt) = block.find('>') else {
        return String::new();
    };
    decode_entities(strip_cdata(block[gt + 1..].trim()).trim())
}

fn strip_cdata(value: &str) -> &str {
    value
        .strip_prefix("<![CDATA[")
        .and_then(|rest| rest.strip_suffix("]]>"))
        .unwrap_or(value)
}

fn decode_entities(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn sanitize_login(login: &str) -> String {
    let cleaned: String = login
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.len() < 3 {
        format!("user_{cleaned}")
    } else {
        cleaned.chars().take(32).collect()
    }
}

fn rust_status(status: &str) -> &'static str {
    match status {
        "publish" | "published" => "published",
        "private" => "private",
        "pending" => "pending",
        "future" | "scheduled" => "draft",
        _ => "draft",
    }
}

fn wxr_status(status: &str) -> &'static str {
    match status {
        "published" => "publish",
        "private" => "private",
        "pending" => "pending",
        "scheduled" => "future",
        "trash" => "trash",
        _ => "draft",
    }
}

fn xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn xml_attr(value: &str) -> String {
    xml_text(value).replace('"', "&quot;")
}

fn cdata(value: &str) -> String {
    format!("<![CDATA[{}]]>", value.replace("]]>", "]]]]><![CDATA[>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_html_becomes_text() {
        let body = imported_body("<p>Hello <strong>world</strong></p>");
        assert!(body.contains("Hello"));
        assert!(body.contains("world"));
        assert!(!body.contains("<strong>"));
    }
}
