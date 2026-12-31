use std::collections::BTreeMap;

use rustpress_visual_editor::{
    CollectionItem, Document, LinkItem, PostCard, RenderContext, Rendered, parse, render,
};

use crate::content::{self, Post};
use crate::db::Pool;
use crate::error::AppError;
use crate::media;
use crate::menus;
use crate::plugins;
use crate::render::markdown_to_html;
use crate::settings;
use crate::users;

pub const PLUGIN_ID: &str = rustpress_visual_editor::PLUGIN_ID;

pub async fn sync_plugin_meta(pool: &Pool) -> Result<(), AppError> {
    sqlx::query("UPDATE plugins SET name = $1, version = $2 WHERE id = $3")
        .bind(rustpress_visual_editor::PLUGIN_NAME)
        .bind(rustpress_visual_editor::PLUGIN_VERSION)
        .bind(PLUGIN_ID)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn enabled(pool: &Pool) -> Result<bool, AppError> {
    let flag: Option<i64> = sqlx::query_scalar("SELECT enabled FROM plugins WHERE id = $1")
        .bind(PLUGIN_ID)
        .fetch_optional(pool)
        .await?;
    Ok(flag == Some(1))
}

pub async fn load_document(pool: &Pool, post_id: i64) -> Result<Option<Document>, AppError> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT document FROM visual_documents WHERE post_id = $1")
            .bind(post_id)
            .fetch_optional(pool)
            .await?;
    match raw {
        Some(raw) => parse(&raw).map(Some).map_err(AppError::Invalid),
        None => Ok(None),
    }
}

pub async fn save_document(pool: &Pool, post_id: i64, raw: &str) -> Result<Document, AppError> {
    let document = parse(raw).map_err(AppError::Invalid)?;
    let stored = serde_json::to_string(&document)
        .map_err(|_| AppError::Invalid("Could not store the visual document.".into()))?;
    let now = crate::auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO visual_documents (post_id, document, updated_at) VALUES ($1, $2, $3)
         ON CONFLICT(post_id) DO UPDATE SET document = excluded.document, updated_at = excluded.updated_at",
    )
    .bind(post_id)
    .bind(&stored)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(document)
}

pub async fn resolve_post_document(pool: &Pool, post: &Post) -> Result<Option<Document>, AppError> {
    if let Some(doc) = load_document(pool, post.id).await? {
        return Ok(Some(doc));
    }
    if post.post_type == "page" {
        return assigned_document(pool, "page").await;
    }
    let specific = format!("single:{}", post.post_type);
    if let Some(doc) = assigned_document(pool, &specific).await? {
        return Ok(Some(doc));
    }
    assigned_document(pool, "single").await
}

pub async fn render_post(pool: &Pool, post: &Post) -> Result<Option<Rendered>, AppError> {
    if !enabled(pool).await? {
        return Ok(None);
    }
    let Some(document) = resolve_post_document(pool, post).await? else {
        return Ok(None);
    };
    let ctx = context_for(pool, post).await?;
    Ok(Some(render(&document, &ctx)))
}

pub async fn export_html(pool: &Pool, post: &Post, doc: &Document) -> Result<String, AppError> {
    let ctx = context_for(pool, post).await?;
    Ok(rustpress_visual_editor::export_html(doc, &ctx, &post.title))
}

pub async fn decorate(pool: &Pool, html: String, post: Option<&Post>) -> Result<String, AppError> {
    if !enabled(pool).await? {
        return Ok(html);
    }
    let mut html = html;
    let mut links = String::from(
        "<link rel=\"stylesheet\" href=\"/static/visual-editor.css\"><link rel=\"stylesheet\" href=\"/visual/theme.css\">",
    );
    if let Some(post) = post {
        links.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"/visual/posts/{}/css\">",
            post.id
        ));
    }
    if let Some(index) = html.find("</head>") {
        html.insert_str(index, &links);
    }
    if let Some(header) = assigned_html(pool, "header", post).await? {
        html = replace_tag(&html, "header", "site-header", &header);
    }
    if let Some(footer) = assigned_html(pool, "footer", post).await? {
        html = replace_tag(&html, "footer", "site-footer", &footer);
    }
    let location = match post.map(|item| item.post_type.as_str()) {
        Some("page") => "page",
        Some(_) => "single",
        None if html.contains("No posts yet") || html.contains("post-list") => "archive",
        None => "",
    };
    let own_document = match post {
        Some(item) => load_document(pool, item.id).await?.is_some(),
        None => false,
    };
    if !location.is_empty()
        && !own_document
        && let Some(body) = assigned_html(pool, location, post).await?
    {
        html = replace_main(&html, &body);
    }
    let popups = popup_html(pool, post).await?;
    let tail = format!("{popups}<script src=\"/static/visual-editor.js\" defer></script>");
    if let Some(index) = html.rfind("</body>") {
        html.insert_str(index, &tail);
    }
    Ok(html)
}

pub async fn theme_css(pool: &Pool) -> Result<String, AppError> {
    if !enabled(pool).await? {
        return Ok(String::new());
    }
    let mut css = String::new();
    for location in ["header", "footer", "archive", "popup"] {
        if location == "popup" {
            for document in popup_documents(pool).await? {
                css.push_str(&render(&document, &RenderContext::default()).css);
            }
            continue;
        }
        if let Some(document) = assigned_document(pool, location).await? {
            css.push_str(&render(&document, &RenderContext::default()).css);
        }
    }
    Ok(css)
}

pub async fn context_for(pool: &Pool, post: &Post) -> Result<RenderContext, AppError> {
    let featured = match post.featured_media_id {
        Some(id) => media::find_by_id(pool, id).await?,
        None => None,
    };
    let author = users::find_account(pool, post.author_id).await?;
    let posts = content::list_published_posts(pool, 6).await?;
    let style = settings::get_raw(pool, "permalink_style")
        .await
        .unwrap_or_else(|_| "slug".into());
    let mut cards = Vec::new();
    for item in posts {
        let image = match item.featured_media_id {
            Some(id) => media::find_by_id(pool, id)
                .await?
                .map(|media| media.url())
                .unwrap_or_default(),
            None => String::new(),
        };
        cards.push(PostCard {
            title: item.title.clone(),
            href: content::permalink(&style, &item),
            excerpt: item.excerpt.clone(),
            image,
        });
    }
    let categories = content::list_terms(pool, "category")
        .await?
        .into_iter()
        .map(|term| LinkItem {
            href: format!("/category/{}", term.slug),
            label: term.name,
        })
        .collect();
    let tags = content::list_terms(pool, "tag")
        .await?
        .into_iter()
        .map(|term| LinkItem {
            href: format!("/tag/{}", term.slug),
            label: term.name,
        })
        .collect();
    let pages = content::list_published(pool, "page")
        .await?
        .into_iter()
        .map(|page| LinkItem {
            href: format!("/{}", page.slug),
            label: page.title,
        })
        .collect();
    let menu = menus::public_nav(pool, "")
        .await?
        .into_iter()
        .map(|item| LinkItem {
            label: item.label,
            href: item.href,
        })
        .collect();
    let collections = load_collections(pool, &style).await?;
    let active_item = Some(build_collection_item(pool, post, &style).await?);
    let comments_html = render_comments_html(pool, post).await?;
    Ok(RenderContext {
        post_id: post.id,
        post_title: post.title.clone(),
        post_excerpt: post.excerpt.clone(),
        post_content_html: markdown_to_html(&post.body_markdown),
        featured_url: featured.as_ref().map(|item| item.url()).unwrap_or_default(),
        featured_alt: featured.map(|item| item.alt).unwrap_or_default(),
        author_name: author.map(|item| item.display_name).unwrap_or_default(),
        site_title: settings::load(pool).await?.title,
        site_logo: String::new(),
        comments_html,
        posts: cards,
        collections,
        active_item,
        categories,
        pages,
        tags,
        menu,
        archives: vec![LinkItem {
            label: "All posts".into(),
            href: "/".into(),
        }],
        globals: load_globals(pool).await?,
        ..RenderContext::default()
    })
}

async fn render_comments_html(pool: &Pool, post: &Post) -> Result<String, AppError> {
    let items = crate::comments::list_approved(pool, post.id).await?;
    let mut out = String::from("<section class=\"ve-comments\">");
    if items.is_empty() {
        out.push_str("<p class=\"ve-comments-empty\">No comments yet. Be the first to share your thoughts.</p>");
    } else {
        out.push_str("<ul class=\"ve-comments-list\">");
        for c in &items {
            out.push_str(&format!(
                "<li class=\"ve-comment-item\"><div class=\"ve-comment-meta\"><strong>{}</strong></div><p>{}</p></li>",
                rustpress_visual_editor::escape(&c.author_name),
                rustpress_visual_editor::escape(&c.body),
            ));
        }
        out.push_str("</ul>");
    }
    let discussion = settings::discussion(pool).await?;
    if discussion.comments_enabled && post.comments_open {
        let slug = rustpress_visual_editor::escape(&post.slug);
        out.push_str(&format!(
            "<form class=\"ve-form ve-form-grid ve-comment-form\" method=\"post\" action=\"/{slug}/comment\"><div class=\"ve-form-field\"><label for=\"ve-c-name\">Your Name</label><input id=\"ve-c-name\" name=\"author_name\" type=\"text\" placeholder=\"Jane Lama\" required></div><div class=\"ve-form-field\"><label for=\"ve-c-email\">Email</label><input id=\"ve-c-email\" name=\"author_email\" type=\"email\" placeholder=\"jane@example.com\" required></div><div class=\"ve-form-field ve-form-span-full\"><label for=\"ve-c-body\">Comment</label><textarea id=\"ve-c-body\" name=\"body\" rows=\"3\" placeholder=\"Write your comment here...\" required></textarea></div><div class=\"ve-form-actions ve-form-span-full\"><button type=\"submit\" class=\"ve-form-submit\">Post Comment</button></div></form>"
        ));
    }
    out.push_str("</section>");
    Ok(out)
}

async fn build_collection_item(
    pool: &Pool,
    row: &Post,
    permalink_style: &str,
) -> Result<CollectionItem, AppError> {
    let image = match row.featured_media_id {
        Some(id) => media::find_by_id(pool, id)
            .await?
            .map(|m| m.url())
            .unwrap_or_default(),
        None => String::new(),
    };
    let href = if row.post_type == "post" {
        content::permalink(permalink_style, row)
    } else if row.post_type == "page" {
        format!("/{}", row.slug)
    } else {
        format!("/{}/{}", row.post_type, row.slug)
    };
    let mut fields = BTreeMap::new();
    if let Some(author) = users::find_account(pool, row.author_id).await? {
        fields.insert("author".into(), author.display_name);
    }
    let post_cats = content::terms_for_post(pool, row.id, "category").await?;
    if let Some(first_cat) = post_cats.first() {
        fields.insert("category".into(), first_cat.name.clone());
    }
    if !matches!(row.post_type.as_str(), "post" | "page") {
        for f in crate::types::fields_for(pool, &row.post_type, Some(row.id)).await? {
            fields.insert(f.key, f.value);
        }
        if !image.is_empty() && fields.get("photo").is_none_or(|v| v.trim().is_empty()) {
            fields.insert("photo".into(), image.clone());
        }
    }
    let excerpt = if row.excerpt.trim().is_empty() {
        row.body_markdown
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .chars()
            .take(140)
            .collect()
    } else {
        row.excerpt.clone()
    };
    let date = row
        .published_at
        .as_deref()
        .map(|d| d.chars().take(10).collect())
        .unwrap_or_default();
    Ok(CollectionItem {
        title: row.title.clone(),
        slug: row.slug.clone(),
        href,
        excerpt,
        post_type: row.post_type.clone(),
        image,
        date,
        fields,
    })
}

async fn load_collections(
    pool: &Pool,
    permalink_style: &str,
) -> Result<BTreeMap<String, Vec<CollectionItem>>, AppError> {
    let mut type_slugs = vec!["post".to_string(), "page".to_string()];
    for pt in crate::types::list_types(pool).await? {
        if pt.public && !type_slugs.contains(&pt.slug) {
            type_slugs.push(pt.slug);
        }
    }
    let mut collections = BTreeMap::new();
    let mut all_items = Vec::new();
    for slug in type_slugs {
        let rows = content::list_published(pool, &slug).await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let item = build_collection_item(pool, &row, permalink_style).await?;
            all_items.push(item.clone());
            items.push(item);
        }
        collections.insert(slug, items);
    }
    collections.insert("all".into(), all_items);
    Ok(collections)
}

pub async fn preview_data(
    pool: &Pool,
    post_id: Option<i64>,
    template_kind: Option<&str>,
) -> Result<serde_json::Value, AppError> {
    let style = settings::get_raw(pool, "permalink_style")
        .await
        .unwrap_or_else(|_| "slug".into());
    let collections = load_collections(pool, &style).await?;
    let mut active_item = None;
    if let Some(id) = post_id
        && id > 0
        && let Some(post) = content::find_by_id(pool, id).await?
    {
        active_item = Some(build_collection_item(pool, &post, &style).await?);
    }
    if active_item.is_none()
        && let Some(kind) = template_kind
    {
        let target_type = kind.strip_prefix("single:").or(match kind {
            "single" => Some("post"),
            "page" => Some("page"),
            _ => None,
        });
        if let Some(pt) = target_type {
            active_item = collections.get(pt).and_then(|v| v.first().cloned());
        }
    }
    Ok(serde_json::json!({
        "collections": collections,
        "activeItem": active_item,
    }))
}

pub async fn list_templates_full(
    pool: &Pool,
) -> Result<Vec<(i64, String, String, String)>, AppError> {
    Ok(sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT id, name, kind, document FROM visual_templates ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?)
}

async fn load_globals(pool: &Pool) -> Result<BTreeMap<String, Document>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String)>("SELECT id, document FROM visual_templates")
        .fetch_all(pool)
        .await?;
    let mut globals = BTreeMap::new();
    for (id, raw) in rows {
        if let Ok(document) = parse(&raw) {
            globals.insert(id.to_string(), document);
        }
    }
    Ok(globals)
}

async fn assigned_document(pool: &Pool, location: &str) -> Result<Option<Document>, AppError> {
    let raw: Option<String> = sqlx::query_scalar(
        "SELECT t.document FROM visual_assignments a JOIN visual_templates t ON t.id = a.template_id WHERE a.location = $1",
    )
    .bind(location)
    .fetch_optional(pool)
    .await?;
    match raw {
        Some(raw) => parse(&raw).map(Some).map_err(AppError::Invalid),
        None => Ok(None),
    }
}

pub async fn canvas_chrome(pool: &Pool, post: &Post) -> Result<(String, String), AppError> {
    if !enabled(pool).await? {
        return Ok((String::new(), String::new()));
    }
    let header = assigned_html(pool, "header", Some(post))
        .await?
        .map(|h| format!("<div class=\"ve-global-chrome ve-global-header\">{h}</div>"))
        .unwrap_or_default();
    let footer = assigned_html(pool, "footer", Some(post))
        .await?
        .map(|f| format!("<div class=\"ve-global-chrome ve-global-footer\">{f}</div>"))
        .unwrap_or_default();
    Ok((header, footer))
}

async fn assigned_html(
    pool: &Pool,
    location: &str,
    post: Option<&Post>,
) -> Result<Option<String>, AppError> {
    let Some(document) = assigned_document(pool, location).await? else {
        return Ok(None);
    };
    let ctx = if let Some(post) = post {
        context_for(pool, post).await?
    } else {
        RenderContext {
            site_title: settings::load(pool).await?.title,
            ..RenderContext::default()
        }
    };
    Ok(Some(render(&document, &ctx).html))
}

async fn popup_documents(pool: &Pool) -> Result<Vec<Document>, AppError> {
    let rows = sqlx::query_scalar::<_, String>(
        "SELECT document FROM visual_templates WHERE kind = 'popup' ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    let mut documents = Vec::new();
    for raw in rows {
        if let Ok(document) = parse(&raw) {
            documents.push(document);
        }
    }
    Ok(documents)
}

async fn popup_html(pool: &Pool, post: Option<&Post>) -> Result<String, AppError> {
    let ctx = if let Some(post) = post {
        context_for(pool, post).await?
    } else {
        RenderContext::default()
    };
    let mut html = String::new();
    for (index, document) in popup_documents(pool).await?.into_iter().enumerate() {
        let trigger = document
            .settings
            .get("popup_trigger")
            .cloned()
            .unwrap_or_else(|| "load".into());
        let delay = document
            .settings
            .get("popup_delay")
            .cloned()
            .unwrap_or_else(|| "0".into());
        let selector = document
            .settings
            .get("popup_selector")
            .cloned()
            .unwrap_or_default();
        let rendered = render(&document, &ctx);
        html.push_str(&format!(
            "<dialog class=\"ve-popup\" id=\"ve-popup-{index}\" data-trigger=\"{}\" data-delay=\"{}\" data-selector=\"{}\" aria-label=\"Popup\"><form method=\"dialog\"><button value=\"close\">Close</button></form>{}</dialog>",
            rustpress_visual_editor::escape(&trigger),
            rustpress_visual_editor::escape(&delay),
            rustpress_visual_editor::escape(&selector),
            rendered.html
        ));
    }
    Ok(html)
}

fn replace_tag(html: &str, tag: &str, class_name: &str, inner: &str) -> String {
    let open = format!("<{tag} class=\"{class_name}\"");
    let Some(start) = html.find(&open) else {
        return html.to_string();
    };
    let Some(rel_end) = html[start..].find(&format!("</{tag}>")) else {
        return html.to_string();
    };
    let end = start + rel_end + tag.len() + 3;
    let mut out = String::new();
    out.push_str(&html[..start]);
    out.push_str(&format!(
        "<{tag} class=\"{class_name} ve-theme\">{inner}</{tag}>"
    ));
    out.push_str(&html[end..]);
    out
}

fn replace_main(html: &str, inner: &str) -> String {
    let Some(start) = html.find("<main") else {
        return html.to_string();
    };
    let Some(open_end) = html[start..].find('>') else {
        return html.to_string();
    };
    let content_start = start + open_end + 1;
    let Some(rel_end) = html[content_start..].find("</main>") else {
        return html.to_string();
    };
    let mut out = String::new();
    out.push_str(&html[..content_start]);
    out.push_str(inner);
    out.push_str(&html[content_start + rel_end..]);
    out
}

pub async fn save_template(
    pool: &Pool,
    name: &str,
    kind: &str,
    raw: &str,
) -> Result<i64, AppError> {
    let name = name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::Invalid("Enter a template name.".into()));
    }
    if !matches!(
        kind,
        "page"
            | "section"
            | "mobile"
            | "popup"
            | "header"
            | "footer"
            | "single"
            | "archive"
            | "widget"
    ) {
        return Err(AppError::Invalid("Choose a template kind.".into()));
    }
    let document = parse(raw).map_err(AppError::Invalid)?;
    let stored = serde_json::to_string(&document)
        .map_err(|_| AppError::Invalid("Could not store the template.".into()))?;
    let now = crate::auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO visual_templates (name, kind, document, created_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(name)
    .bind(kind)
    .bind(&stored)
    .bind(&now)
    .execute(pool)
    .await?;
    let id: i64 = sqlx::query_scalar("SELECT MAX(id) FROM visual_templates")
        .fetch_one(pool)
        .await?;
    Ok(id)
}

pub async fn assign(pool: &Pool, location: &str, template_id: i64) -> Result<(), AppError> {
    let valid_cpt = location.strip_prefix("single:").is_some_and(|slug| {
        !slug.is_empty()
            && slug.len() <= 40
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    });
    if !matches!(
        location,
        "header" | "footer" | "single" | "page" | "archive"
    ) && !valid_cpt
    {
        return Err(AppError::Invalid("Choose a theme location.".into()));
    }
    sqlx::query(
        "INSERT INTO visual_assignments (location, template_id) VALUES ($1, $2)
         ON CONFLICT(location) DO UPDATE SET template_id = excluded.template_id",
    )
    .bind(location)
    .bind(template_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_assignments(pool: &Pool) -> Result<Vec<(String, i64, String)>, AppError> {
    let rows = sqlx::query_as::<_, (String, i64, String)>(
        "SELECT a.location, a.template_id, COALESCE(t.name, '')
         FROM visual_assignments a
         LEFT JOIN visual_templates t ON t.id = a.template_id
         ORDER BY a.location",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn unassign(pool: &Pool, location: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM visual_assignments WHERE location = $1")
        .bind(location)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn load_template(
    pool: &Pool,
    id: i64,
) -> Result<Option<(i64, String, String, Document)>, AppError> {
    let row = sqlx::query_as::<_, (i64, String, String, String)>(
        "SELECT id, name, kind, document FROM visual_templates WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    match row {
        Some((id, name, kind, raw)) => {
            let doc = parse(&raw).map_err(AppError::Invalid)?;
            Ok(Some((id, name, kind, doc)))
        }
        None => Ok(None),
    }
}

pub async fn update_template(pool: &Pool, id: i64, raw: &str) -> Result<Document, AppError> {
    let document = parse(raw).map_err(AppError::Invalid)?;
    let stored = serde_json::to_string(&document)
        .map_err(|_| AppError::Invalid("Could not store the template.".into()))?;
    let updated = sqlx::query("UPDATE visual_templates SET document = $1 WHERE id = $2")
        .bind(&stored)
        .bind(id)
        .execute(pool)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::Invalid("Template not found.".into()));
    }
    Ok(document)
}

pub async fn rename_template(pool: &Pool, id: i64, name: &str) -> Result<(), AppError> {
    let name = name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::Invalid("Enter a template name.".into()));
    }
    let updated = sqlx::query("UPDATE visual_templates SET name = $1 WHERE id = $2")
        .bind(name)
        .bind(id)
        .execute(pool)
        .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::Invalid("Template not found.".into()));
    }
    Ok(())
}

pub async fn delete_template(pool: &Pool, id: i64) -> Result<bool, AppError> {
    sqlx::query("DELETE FROM visual_assignments WHERE template_id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    let deleted = sqlx::query("DELETE FROM visual_templates WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(deleted.rows_affected() > 0)
}

pub async fn list_templates(pool: &Pool) -> Result<Vec<(i64, String, String)>, AppError> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, name, kind FROM visual_templates ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn save_form(pool: &Pool, post_id: i64, payload: &str) -> Result<i64, AppError> {
    if payload.len() > 8_000 {
        return Err(AppError::Invalid("That form is too large.".into()));
    }
    let now = crate::auth::now_rfc3339()?;
    sqlx::query(
        "INSERT INTO visual_form_entries (post_id, payload, created_at) VALUES ($1, $2, $3)",
    )
    .bind(post_id)
    .bind(payload)
    .bind(&now)
    .execute(pool)
    .await?;
    let id: i64 = sqlx::query_scalar("SELECT MAX(id) FROM visual_form_entries")
        .fetch_one(pool)
        .await?;
    Ok(id)
}

pub async fn list_forms(pool: &Pool) -> Result<Vec<(i64, String, String)>, AppError> {
    sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, payload, created_at FROM visual_form_entries ORDER BY id DESC LIMIT 100",
    )
    .fetch_all(pool)
    .await
    .map_err(Into::into)
}

#[derive(Clone, Debug, Default)]
pub struct FormSettings {
    pub notify_email: String,
    pub webhook_url: String,
    pub stripe_secret_key: String,
}

pub async fn load_form_settings(pool: &Pool) -> Result<FormSettings, AppError> {
    Ok(FormSettings {
        notify_email: settings::get_raw(pool, "visual_form_notify_email")
            .await
            .unwrap_or_default(),
        webhook_url: settings::get_raw(pool, "visual_form_webhook_url")
            .await
            .unwrap_or_default(),
        stripe_secret_key: settings::get_raw(pool, "visual_stripe_secret_key")
            .await
            .unwrap_or_default(),
    })
}

pub async fn save_form_settings(
    pool: &Pool,
    notify_email: &str,
    webhook_url: &str,
    stripe_secret_key: &str,
) -> Result<(), AppError> {
    let email = notify_email.trim();
    if !email.is_empty() && (!email.contains('@') || email.len() > 200) {
        return Err(AppError::Invalid(
            "Enter a valid notification email.".into(),
        ));
    }
    let hook = webhook_url.trim();
    if !hook.is_empty()
        && ((!hook.starts_with("https://") && !hook.starts_with("http://")) || hook.len() > 500)
    {
        return Err(AppError::Invalid(
            "Webhook URL must start with http:// or https://.".into(),
        ));
    }
    let stripe = stripe_secret_key.trim();
    if stripe.len() > 300 {
        return Err(AppError::Invalid("Stripe secret key is too long.".into()));
    }
    settings::put_raw(pool, "visual_form_notify_email", email).await?;
    settings::put_raw(pool, "visual_form_webhook_url", hook).await?;
    if !stripe.is_empty() {
        settings::put_raw(pool, "visual_stripe_secret_key", stripe).await?;
    }
    Ok(())
}

pub async fn notify_form_submission(
    pool: &Pool,
    entry_id: i64,
    post_id: i64,
    element_id: &str,
    payload: &str,
) {
    let Ok(cfg) = load_form_settings(pool).await else {
        return;
    };
    if !cfg.notify_email.is_empty()
        && let Ok(mail_cfg) = settings::mail(pool).await
        && mail_cfg.enabled()
    {
        let body = format!(
            "New Rusto form submission #{entry_id} (post #{post_id}, widget {element_id}):\n\n{payload}\n"
        );
        if let Err(err) = crate::mail::send_text(
            &mail_cfg,
            &cfg.notify_email,
            &format!("New form submission #{entry_id}"),
            body,
        )
        .await
        {
            tracing::warn!(%err, "form notification email failed");
        }
    }
    if !cfg.webhook_url.is_empty() {
        let url = cfg.webhook_url.clone();
        let mut fields = BTreeMap::new();
        for line in payload.lines() {
            if let Some((k, v)) = line.split_once(':') {
                fields.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        let json_body = serde_json::json!({
            "event": "form.submitted",
            "entry_id": entry_id,
            "post_id": post_id,
            "element_id": element_id,
            "fields": fields,
            "raw": payload,
        });
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(8))
                .build();
            if let Ok(client) = client
                && let Err(err) = client.post(&url).json(&json_body).send().await
            {
                tracing::warn!(%err, webhook = %url, "form webhook dispatch failed");
            }
        });
    }
}

fn csv_cell(raw: &str) -> String {
    let trimmed = raw.trim_start();
    let safe = if trimmed.starts_with(['=', '+', '-', '@']) {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

pub async fn export_forms_csv(pool: &Pool) -> Result<String, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, String, String)>(
        "SELECT id, COALESCE(post_id, 0), payload, created_at FROM visual_form_entries ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await?;
    let mut out = String::from("id,post_id,created_at,payload\r\n");
    for (id, post_id, payload, created_at) in rows {
        out.push_str(&format!(
            "{id},{post_id},{},{}\r\n",
            csv_cell(&created_at),
            csv_cell(&payload)
        ));
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct Pledge {
    pub id: i64,
    pub post_id: i64,
    pub post_title: String,
    pub donor_name: String,
    pub donor_email: String,
    pub amount_display: String,
    pub status: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Clone, Debug)]
pub struct PledgeOutcome {
    pub pledge_id: i64,
    pub amount_dollars: u64,
    pub new_raised: Option<String>,
    pub new_pct: Option<u8>,
    pub checkout_url: Option<String>,
}

pub fn parse_money_dollars(raw: &str) -> u64 {
    let digits: String = raw
        .split('.')
        .next()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse::<u64>().unwrap_or(0)
}

pub fn format_money_dollars(amount: u64) -> String {
    let s = amount.to_string();
    let mut grouped = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("$ {}", grouped.chars().rev().collect::<String>())
}

pub struct PledgeInput<'a> {
    pub public_url: &'a str,
    pub post_id: i64,
    pub donor_name: &'a str,
    pub donor_email: &'a str,
    pub amount_dollars: u64,
    pub note: &'a str,
    pub payment_mode: &'a str,
}

pub async fn record_pledge(pool: &Pool, input: PledgeInput<'_>) -> Result<PledgeOutcome, AppError> {
    let public_url = input.public_url;
    let post_id = input.post_id;
    let donor_name = input.donor_name.trim();
    let donor_email = input.donor_email.trim();
    let amount_dollars = input.amount_dollars;
    let note = input.note.trim();
    let payment_mode = input.payment_mode;
    if donor_name.is_empty() || donor_name.len() > 120 {
        return Err(AppError::Invalid("Enter your name.".into()));
    }
    if !donor_email.contains('@') || donor_email.len() > 200 {
        return Err(AppError::Invalid("Enter a valid email address.".into()));
    }
    if amount_dollars == 0 || amount_dollars > 1_000_000 {
        return Err(AppError::Invalid(
            "Enter a pledge amount between $1 and $1,000,000.".into(),
        ));
    }
    let amount_cents = (amount_dollars as i64) * 100;
    let now = crate::auth::now_rfc3339()?;

    let mut checkout_url = None;
    let status = if payment_mode == "stripe" {
        let cfg = load_form_settings(pool).await?;
        if !cfg.stripe_secret_key.is_empty() {
            let title = if post_id > 0 {
                content::find_by_id(pool, post_id)
                    .await?
                    .map(|p| p.title)
                    .unwrap_or_else(|| "Campaign Pledge".into())
            } else {
                "Campaign Pledge".into()
            };
            checkout_url = Some(
                create_stripe_checkout(
                    &cfg.stripe_secret_key,
                    public_url,
                    post_id,
                    &title,
                    amount_cents,
                    donor_email,
                )
                .await?,
            );
            "pending"
        } else {
            "completed"
        }
    } else {
        "completed"
    };

    sqlx::query(
        "INSERT INTO visual_pledges (post_id, donor_name, donor_email, amount_cents, currency, status, note, created_at)
         VALUES ($1, $2, $3, $4, 'USD', $5, $6, $7)",
    )
    .bind(post_id)
    .bind(donor_name)
    .bind(donor_email)
    .bind(amount_cents)
    .bind(status)
    .bind(note)
    .bind(&now)
    .execute(pool)
    .await?;
    let pledge_id: i64 = sqlx::query_scalar("SELECT MAX(id) FROM visual_pledges")
        .fetch_one(pool)
        .await?;

    let mut new_raised = None;
    let mut new_pct = None;
    if status == "completed"
        && post_id > 0
        && let Some(post) = content::find_by_id(pool, post_id).await?
        && !matches!(post.post_type.as_str(), "post" | "page")
    {
        let fields = crate::types::fields_for(pool, &post.post_type, Some(post.id)).await?;
        if let Some(raised_field) = fields.iter().find(|f| f.key == "raised") {
            let prev = parse_money_dollars(&raised_field.value);
            let next_total = prev.saturating_add(amount_dollars);
            let formatted = format_money_dollars(next_total);
            crate::types::save_meta(pool, post.id, "raised", &formatted).await?;
            new_raised = Some(formatted);

            if let Some(pct_field) = fields.iter().find(|f| f.key == "pct") {
                let goal_dollars = fields
                    .iter()
                    .find(|f| f.key == "goal")
                    .map(|f| parse_money_dollars(&f.value))
                    .filter(|g| *g > 0)
                    .unwrap_or_else(|| {
                        let prev_pct = pct_field.value.trim().parse::<u64>().unwrap_or(0);
                        if prev > 0 && prev_pct > 0 {
                            (prev * 100) / prev_pct
                        } else {
                            20_000
                        }
                    });
                let computed = ((next_total * 100) / goal_dollars.max(1)).min(100) as u8;
                crate::types::save_meta(pool, post.id, "pct", &computed.to_string()).await?;
                new_pct = Some(computed);
            }
        }
    }

    let summary_payload = format!(
        "type: pledge\namount: ${amount_dollars}\ndonor_name: {donor_name}\ndonor_email: {donor_email}\nstatus: {status}\nnote: {note}"
    );
    if let Ok(entry_id) = save_form(pool, post_id, &summary_payload).await {
        notify_form_submission(pool, entry_id, post_id, "pledge", &summary_payload).await;
    }

    Ok(PledgeOutcome {
        pledge_id,
        amount_dollars,
        new_raised,
        new_pct,
        checkout_url,
    })
}

async fn create_stripe_checkout(
    secret_key: &str,
    public_url: &str,
    post_id: i64,
    title: &str,
    amount_cents: i64,
    donor_email: &str,
) -> Result<String, AppError> {
    let base = public_url.trim_end_matches('/');
    let success = format!("{base}/?pledge=success&post_id={post_id}");
    let cancel = format!("{base}/?pledge=cancelled&post_id={post_id}");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| AppError::Config(format!("http client: {e}")))?;
    let params = [
        ("mode", "payment".to_string()),
        ("success_url", success),
        ("cancel_url", cancel),
        ("customer_email", donor_email.to_string()),
        ("line_items[0][quantity]", "1".to_string()),
        ("line_items[0][price_data][currency]", "usd".to_string()),
        (
            "line_items[0][price_data][unit_amount]",
            amount_cents.to_string(),
        ),
        (
            "line_items[0][price_data][product_data][name]",
            format!("Support: {title}"),
        ),
    ];
    let resp = client
        .post("https://api.stripe.com/v1/checkout/sessions")
        .bearer_auth(secret_key)
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::Config(format!("Stripe request failed: {e}")))?;
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Config(format!("Stripe response invalid: {e}")))?;
    body.get("url")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| {
            let msg = body
                .pointer("/error/message")
                .and_then(|v| v.as_str())
                .unwrap_or("Stripe checkout could not be created.");
            AppError::Invalid(msg.into())
        })
}

pub async fn list_pledges(pool: &Pool) -> Result<Vec<Pledge>, AppError> {
    let rows = sqlx::query_as::<_, (i64, i64, String, String, String, i64, String, String, String)>(
        "SELECT pl.id, pl.post_id, COALESCE(p.title, 'General Campaign'), pl.donor_name, pl.donor_email,
                pl.amount_cents, pl.status, pl.note, pl.created_at
         FROM visual_pledges pl
         LEFT JOIN posts p ON p.id = pl.post_id
         ORDER BY pl.id DESC LIMIT 50",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                post_id,
                post_title,
                donor_name,
                donor_email,
                cents,
                status,
                note,
                created_at,
            )| {
                Pledge {
                    id,
                    post_id,
                    post_title,
                    donor_name,
                    donor_email,
                    amount_display: format_money_dollars((cents.max(0) / 100) as u64),
                    status,
                    note,
                    created_at,
                }
            },
        )
        .collect())
}

pub fn skip_wasm(plugin: &plugins::Plugin) -> bool {
    plugin.wasm_path.is_empty()
}
