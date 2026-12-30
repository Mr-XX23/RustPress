use askama::Template;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::comments::{self, Comment};
use crate::content::{self, Post, Term};
use crate::error::AppError;
use crate::feed;
use crate::i18n::Chrome;
use crate::media;
use crate::menus::{self, NavItem};
use crate::render::markdown_to_html;
use crate::routes::see_other;
use crate::settings;

#[derive(serde::Serialize)]
struct HomePost {
    pub title: String,
    pub href: String,
    pub excerpt_html: String,
}

#[derive(Template, serde::Serialize)]
#[template(path = "index.html")]
struct IndexTemplate {
    site_title: String,
    site_tagline: String,
    canonical_url: String,
    meta_description: String,
    menu_items: Vec<NavItem>,
    posts: Vec<HomePost>,
    chrome: Chrome,
    page: i64,
    total_pages: i64,
    prev_href: String,
    next_href: String,
}

#[derive(Template, serde::Serialize)]
#[template(path = "single.html")]
struct SingleTemplate {
    title: String,
    seo_title: String,
    slug: String,
    canonical_url: String,
    meta_description: String,
    og_image: String,
    seo_head_html: String,
    author_login: String,
    author_name: String,
    body_html: String,
    categories: Vec<Term>,
    tags: Vec<Term>,
    fields: Vec<crate::types::Field>,
    extra_terms: Vec<Term>,
    comments: Vec<Comment>,
    comment_notice: String,
    comment_error: String,
    comment_name: String,
    comment_email: String,
    comment_body: String,
    reply_to: Option<i64>,
    site_title: String,
    menu_items: Vec<NavItem>,
    chrome: Chrome,
    featured_url: String,
    featured_alt: String,
    needs_password: bool,
    password_error: String,
    comments_open: bool,
    view_path: String,
}

#[derive(Deserialize)]
pub struct PasswordForm {
    password: String,
}

#[derive(Template, serde::Serialize)]
#[template(path = "archive.html")]
struct ArchiveTemplate {
    site_title: String,
    heading: String,
    canonical_url: String,
    meta_description: String,
    feed_path: String,
    menu_items: Vec<NavItem>,
    posts: Vec<HomePost>,
    chrome: Chrome,
    page: i64,
    total_pages: i64,
    prev_href: String,
    next_href: String,
}

#[derive(Template)]
#[template(path = "search.html")]
struct SearchTemplate {
    site_title: String,
    query: String,
    menu_items: Vec<NavItem>,
    posts: Vec<HomePost>,
    chrome: Chrome,
}

#[derive(Template, serde::Serialize)]
#[template(path = "not_found.html")]
struct NotFoundTemplate {
    site_title: String,
    menu_items: Vec<NavItem>,
    chrome: Chrome,
}

#[derive(Template)]
#[template(path = "error.html")]
pub struct ErrorTemplate {
    pub site_title: String,
    pub menu_items: Vec<NavItem>,
    pub chrome: Chrome,
}

#[derive(Deserialize)]
pub struct PageQuery {
    #[serde(default)]
    page: Option<i64>,
}

#[derive(Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
pub struct CommentQuery {
    #[serde(default)]
    comment: String,
    #[serde(default)]
    reply: String,
    #[serde(default)]
    page: Option<i64>,
}

#[derive(Deserialize)]
pub struct CommentForm {
    author_name: String,
    author_email: String,
    body: String,
    #[serde(default)]
    parent_id: String,
}

pub async fn index(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Query(query): Query<PageQuery>,
) -> Result<Response, AppError> {
    let reading = settings::reading(&state.pool).await?;
    if query.page.is_none()
        && let Some(front_id) = reading.front_page_id
        && let Some(front_page) = content::find_by_id(&state.pool, front_id).await?
        && front_page.post_type == "page"
        && front_page.status == "published"
    {
        return render_single(
            &state,
            &headers,
            front_page,
            CommentView {
                notice: String::new(),
                error: String::new(),
                name: "",
                email: "",
                body: "",
                reply_to: None,
            },
            "/".into(),
            String::new(),
            None,
            false,
        )
        .await;
    }
    let page = query.page.unwrap_or(1).max(1);
    render_posts_index(&state, &headers, page, None, "/").await
}

pub async fn index_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(page): Path<i64>,
) -> Result<Response, AppError> {
    if page < 1 {
        return not_found(&state).await;
    }
    render_posts_index(&state, &headers, page, None, "/").await
}

async fn render_posts_index(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    page: i64,
    heading_override: Option<&str>,
    base_path: &str,
) -> Result<Response, AppError> {
    let reading = settings::reading(&state.pool).await?;
    let per_page = reading.posts_per_page.max(1);
    let total = content::count_published_posts(&state.pool).await?;
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    if page > total_pages && total > 0 {
        return not_found(state).await;
    }
    let offset = (page - 1) * per_page;
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_published_posts_page(&state.pool, per_page, offset)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let site = settings::load(&state.pool).await?;
    let (prev_href, next_href) = page_links(base_path, page, total_pages);
    let canonical_path = if page <= 1 {
        base_path.to_string()
    } else {
        format!("{}/page/{page}", base_path.trim_end_matches('/'))
    };
    let canonical_url = absolute(&state.public_url, &canonical_path);
    let meta_description = site.tagline.clone();
    let html = render_public(
        state,
        &["home.html"],
        IndexTemplate {
            site_title: heading_override
                .map(ToOwned::to_owned)
                .unwrap_or(site.title),
            site_tagline: if heading_override.is_some() {
                String::new()
            } else {
                site.tagline
            },
            canonical_url,
            meta_description,
            menu_items: menus::public_nav(&state.pool, base_path).await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
            page,
            total_pages,
            prev_href,
            next_href,
        },
    )
    .await?;
    Ok(cached_html(headers, html))
}

fn page_links(base_path: &str, page: i64, total_pages: i64) -> (String, String) {
    let prefix = base_path.trim_end_matches('/');
    let prev = if page <= 1 {
        String::new()
    } else if page == 2 {
        if prefix.is_empty() {
            "/".into()
        } else {
            prefix.into()
        }
    } else {
        format!("{prefix}/page/{}", page - 1)
    };
    let next = if page >= total_pages {
        String::new()
    } else {
        format!("{prefix}/page/{}", page + 1)
    };
    (prev, next)
}

pub async fn by_slug(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<CommentQuery>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published(&state.pool, &slug).await? else {
        if is_year(&slug) {
            return date_archive(
                &state,
                &headers,
                &slug,
                None,
                query.page.unwrap_or(1).max(1),
            )
            .await;
        }
        return not_found(&state).await;
    };
    let reading = settings::reading(&state.pool).await?;
    if reading.posts_page_id == Some(post.id) && post.post_type == "page" {
        let page = query.page.unwrap_or(1).max(1);
        return render_posts_index(
            &state,
            &headers,
            page,
            Some(&post.title),
            &format!("/{slug}"),
        )
        .await;
    }
    show_found(&state, &headers, post, query, format!("/{slug}")).await
}

pub async fn by_slug_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((slug, page)): Path<(String, i64)>,
) -> Result<Response, AppError> {
    if page < 1 {
        return not_found(&state).await;
    }
    let Some(post) = content::find_published(&state.pool, &slug).await? else {
        if is_year(&slug) {
            return date_archive(&state, &headers, &slug, None, page).await;
        }
        return not_found(&state).await;
    };
    let reading = settings::reading(&state.pool).await?;
    if reading.posts_page_id == Some(post.id) && post.post_type == "page" {
        return render_posts_index(
            &state,
            &headers,
            page,
            Some(&post.title),
            &format!("/{slug}"),
        )
        .await;
    }
    not_found(&state).await
}

pub async fn date_year_month(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((year, month)): Path<(String, String)>,
    Query(query): Query<PageQuery>,
) -> Result<Response, AppError> {
    if is_year(&year) && is_month(&month) {
        return date_archive(
            &state,
            &headers,
            &year,
            Some(&month),
            query.page.unwrap_or(1).max(1),
        )
        .await;
    }
    if let Some(pt) = crate::types::find_type(&state.pool, &year).await?
        && pt.public
        && let Some(post) = content::find_published(&state.pool, &month).await?
        && post.post_type == pt.slug
    {
        return show_found(
            &state,
            &headers,
            post,
            CommentQuery {
                comment: String::new(),
                reply: String::new(),
                page: None,
            },
            format!("/{year}/{month}"),
        )
        .await;
    }
    not_found(&state).await
}

pub async fn date_year_month_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((year, month, page)): Path<(String, String, i64)>,
) -> Result<Response, AppError> {
    if !is_year(&year) || !is_month(&month) || page < 1 {
        return not_found(&state).await;
    }
    date_archive(&state, &headers, &year, Some(&month), page).await
}

pub async fn author(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(login): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Response, AppError> {
    author_archive(&state, &headers, &login, query.page.unwrap_or(1).max(1)).await
}

pub async fn author_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((login, page)): Path<(String, i64)>,
) -> Result<Response, AppError> {
    if page < 1 {
        return not_found(&state).await;
    }
    author_archive(&state, &headers, &login, page).await
}

pub async fn by_post_slug(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<CommentQuery>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published_post(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    show_found(&state, &headers, post, query, format!("/post/{slug}")).await
}

pub async fn by_date(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((year, month, day, slug)): Path<(String, String, String, String)>,
    Query(query): Query<CommentQuery>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published_post(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    let path = format!("/{year}/{month}/{day}/{slug}");
    if content::permalink_for("date", "post", &slug, post.published_at.as_deref()) != path {
        return not_found(&state).await;
    }
    show_found(&state, &headers, post, query, path).await
}

pub async fn unlock_slug(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    unlock_found(&state, &headers, post, form, format!("/{slug}")).await
}

pub async fn unlock_post_slug(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published_post(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    unlock_found(&state, &headers, post, form, format!("/post/{slug}")).await
}

pub async fn unlock_date(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((year, month, day, slug)): Path<(String, String, String, String)>,
    Form(form): Form<PasswordForm>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published_post(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    let path = format!("/{year}/{month}/{day}/{slug}");
    if content::permalink_for("date", "post", &slug, post.published_at.as_deref()) != path {
        return not_found(&state).await;
    }
    unlock_found(&state, &headers, post, form, path).await
}

async fn show_found(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    post: Post,
    query: CommentQuery,
    view_path: String,
) -> Result<Response, AppError> {
    let notice = if query.comment == "pending" {
        "Comment submitted and awaiting moderation.".into()
    } else if query.comment == "approved" {
        "Comment posted.".into()
    } else {
        String::new()
    };
    let reply_to = query.reply.parse::<i64>().ok().filter(|id| *id > 0);
    let reply_to = match reply_to {
        Some(id) if comments::approved_parent(&state.pool, post.id, id).await? => Some(id),
        _ => None,
    };
    render_single(
        state,
        headers,
        post,
        CommentView {
            notice,
            error: String::new(),
            name: "",
            email: "",
            body: "",
            reply_to,
        },
        view_path,
        String::new(),
        None,
        false,
    )
    .await
}

pub async fn show_preview(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    post: Post,
) -> Result<Response, AppError> {
    let view_path = format!("/admin/{}s/{}/preview", post.post_type, post.id);
    render_single(
        state,
        headers,
        post,
        CommentView {
            notice: String::new(),
            error: String::new(),
            name: "",
            email: "",
            body: "",
            reply_to: None,
        },
        view_path,
        String::new(),
        None,
        true,
    )
    .await
}

async fn unlock_found(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    post: Post,
    form: PasswordForm,
    view_path: String,
) -> Result<Response, AppError> {
    let key = crate::routes::operate::client_key(headers);
    if !state.limits.allow(
        "post-password",
        &key,
        crate::limits::LOGIN_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let Some(hash) = post.password_hash.as_deref() else {
        return Ok(see_other(&view_path));
    };
    if crate::auth::verify_password(&form.password, hash) {
        let mut response = see_other(&view_path);
        if let Some(cookie) = unlock_cookie(&post, state.cookie_secure)
            && let Ok(value) = cookie.parse()
        {
            response
                .headers_mut()
                .append(axum::http::header::SET_COOKIE, value);
        }
        return Ok(response);
    }
    crate::auth::delay_failed_login().await;
    render_single(
        state,
        headers,
        post,
        CommentView {
            notice: String::new(),
            error: String::new(),
            name: "",
            email: "",
            body: "",
            reply_to: None,
        },
        view_path,
        "That password did not match.".into(),
        None,
        false,
    )
    .await
}

fn insert_preview_banner(html: String) -> String {
    const BANNER: &str =
        r#"<p class="preview-banner" role="status">Preview. Visitors cannot see this page.</p>"#;
    let Some(start) = html.find("<body") else {
        return format!("{BANNER}{html}");
    };
    let Some(rel_end) = html[start..].find('>') else {
        return format!("{BANNER}{html}");
    };
    let at = start + rel_end + 1;
    let mut out = html;
    out.insert_str(at, BANNER);
    out
}

fn unlocked(headers: &axum::http::HeaderMap, post: &Post) -> bool {
    let Some(hash) = post.password_hash.as_deref() else {
        return true;
    };
    let cookie = format!("rustpress_post_{}", post.id);
    crate::auth::cookie_value(headers, &cookie)
        .is_some_and(|value| crate::routes::csrf_ok(&value, &crate::auth::hash_token(hash)))
}

fn unlock_cookie(post: &Post, secure: bool) -> Option<String> {
    let hash = post.password_hash.as_deref()?;
    let secure_flag = if secure { "; Secure" } else { "" };
    Some(format!(
        "rustpress_post_{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age=864000{secure_flag}",
        post.id,
        crate::auth::hash_token(hash)
    ))
}

pub async fn submit_comment(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Form(form): Form<CommentForm>,
) -> Result<Response, AppError> {
    let key = crate::routes::operate::client_key(&headers);
    if !state.limits.allow(
        "comment",
        &key,
        crate::limits::COMMENT_MAX,
        crate::limits::WINDOW,
    ) {
        return Ok(crate::routes::operate::too_many());
    }
    let Some(post) = content::find_published(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    let discussion = settings::discussion(&state.pool).await?;
    if !discussion.comments_enabled
        || !post.comments_open
        || (post.password_protected() && !unlocked(&headers, &post))
    {
        return not_found(&state).await;
    }
    let parent_id = form
        .parent_id
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0);
    let comment_status = if discussion.comments_auto_approve {
        "approved"
    } else {
        "pending"
    };
    match comments::submit_with_status(
        &state.pool,
        post.id,
        parent_id,
        &form.author_name,
        &form.author_email,
        &form.body,
        comment_status,
    )
    .await
    {
        Ok(comment_id) => {
            let payload = serde_json::json!({
                "event": "comment",
                "id": comment_id,
                "post_id": post.id,
                "status": comment_status,
            })
            .to_string();
            let _ = crate::plugins::run_event_with_payload(
                &state.pool,
                &state.data_dir,
                crate::hooks::Event::Comment,
                &payload,
            )
            .await;
            Ok(see_other(&format!("/{slug}?comment={comment_status}")))
        }
        Err(AppError::Invalid(msg)) => {
            render_single(
                &state,
                &headers,
                post,
                CommentView {
                    notice: String::new(),
                    error: msg,
                    name: &form.author_name,
                    email: &form.author_email,
                    body: &form.body,
                    reply_to: parent_id,
                },
                format!("/{slug}"),
                String::new(),
                None,
                false,
            )
            .await
        }
        Err(err) => Err(err),
    }
}

struct CommentView<'a> {
    notice: String,
    error: String,
    name: &'a str,
    email: &'a str,
    body: &'a str,
    reply_to: Option<i64>,
}

async fn featured_image(
    state: &AppState,
    featured_media_id: Option<i64>,
) -> Result<(String, String), AppError> {
    let Some(id) = featured_media_id else {
        return Ok((String::new(), String::new()));
    };
    let Some(item) = media::find_by_id(&state.pool, id).await? else {
        return Ok((String::new(), String::new()));
    };
    if !item.is_image() {
        return Ok((String::new(), String::new()));
    }
    let alt = if item.alt.is_empty() {
        item.original_name.clone()
    } else {
        item.alt.clone()
    };
    Ok((item.url(), alt))
}

async fn extra_terms(state: &AppState, post_id: i64) -> Result<Vec<Term>, AppError> {
    let mut terms = Vec::new();
    for taxonomy in crate::types::list_taxonomies(&state.pool).await? {
        terms.extend(content::terms_for_post(&state.pool, post_id, &taxonomy.slug).await?);
    }
    Ok(terms)
}

#[allow(clippy::too_many_arguments)]
async fn render_single(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    post: Post,
    view: CommentView<'_>,
    view_path: String,
    password_error: String,
    set_cookie: Option<String>,
    preview: bool,
) -> Result<Response, AppError> {
    let locked = !preview && post.password_protected() && !unlocked(headers, &post);
    let featured = if locked {
        (String::new(), String::new())
    } else {
        featured_image(state, post.featured_media_id).await?
    };
    let names: &[&str] = if post.post_type == "page" {
        &["page.html", "single.html"]
    } else {
        &["single.html"]
    };
    let discussion = settings::discussion(&state.pool).await?;
    let author = crate::users::find_account(&state.pool, post.author_id).await?;
    let (author_login, author_name) = match author {
        Some(acc) => (
            acc.login.clone(),
            if acc.display_name.trim().is_empty() {
                acc.login
            } else {
                acc.display_name
            },
        ),
        None => (String::new(), String::new()),
    };
    let site_title = settings::load(&state.pool).await?.title;
    let visual_rendered = if locked {
        None
    } else {
        crate::visual::render_post(&state.pool, &post).await?
    };
    let seo_meta = if locked {
        crate::seo::SeoMeta::default()
    } else {
        crate::seo::load(&state.pool, post.id).await?
    };
    let (seo_title, meta_description, og_image, seo_head_html) =
        crate::seo::build_head_meta(crate::seo::HeadMetaInput {
            public_url: &state.public_url,
            site_title: &site_title,
            post: &post,
            author_name: &author_name,
            featured_url: &featured.0,
            view_path: &view_path,
            meta: &seo_meta,
            allow_excerpt_fallback: !locked && visual_rendered.is_none(),
            allow_markdown_fallback: false,
        });
    if let Some(rendered) = &visual_rendered
        && rendered.layout == "canvas"
    {
        let filtered_title =
            crate::plugins::apply_filter(&state.pool, &state.data_dir, "filter_title", &seo_title)
                .await?;
        let css_href = if preview {
            format!("/admin/visual/{}/preview.css", post.id)
        } else {
            format!("/visual/posts/{}/css", post.id)
        };
        let (global_head, global_foot, theme_link) = if rendered.global_chrome {
            let (h, f) = crate::visual::canvas_chrome(&state.pool, &post).await?;
            (h, f, "<link rel=\"stylesheet\" href=\"/visual/theme.css\">")
        } else {
            (String::new(), String::new(), "")
        };
        let mut html = format!(
            "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{} · {}</title>{seo_head_html}<link rel=\"preload\" href=\"/static/fonts/plus-jakarta.ttf\" as=\"font\" type=\"font/ttf\" crossorigin><link rel=\"stylesheet\" href=\"/static/visual-editor.css\">{theme_link}<link rel=\"stylesheet\" href=\"{css_href}\"></head><body class=\"ve-canvas-page\">{global_head}{}{global_foot}<script src=\"/static/visual-editor.js\" defer></script></body></html>",
            rustpress_visual_editor::escape(&filtered_title),
            rustpress_visual_editor::escape(&site_title),
            rendered.html
        );
        if preview {
            html = insert_preview_banner(html);
        }
        let mut response = if preview || post.password_protected() {
            let mut resp = Html(html).into_response();
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        } else {
            cached_html(headers, html)
        };
        if preview {
            response.headers_mut().insert(
                header::HeaderName::from_static("x-robots-tag"),
                HeaderValue::from_static("noindex, nofollow"),
            );
        }
        return Ok(response);
    }
    let canonical_url = absolute(&state.public_url, &view_path);
    let filtered_title =
        crate::plugins::apply_filter(&state.pool, &state.data_dir, "filter_title", &post.title)
            .await?;
    let body_html = if locked {
        String::new()
    } else if let Some(rendered) = visual_rendered {
        rendered.html
    } else {
        let raw_html = markdown_to_html(&post.body_markdown);
        let filtered =
            crate::plugins::apply_filter(&state.pool, &state.data_dir, "filter_content", &raw_html)
                .await?;
        if filtered == raw_html {
            raw_html
        } else {
            crate::render::clean_html(&filtered)
        }
    };
    let has_comment_feedback = !view.notice.is_empty() || !view.error.is_empty();
    let html = render_public_for(
        state,
        names,
        SingleTemplate {
            title: filtered_title,
            seo_title,
            slug: post.slug.clone(),
            canonical_url,
            meta_description,
            og_image,
            seo_head_html,
            author_login,
            author_name,
            body_html,
            categories: content::terms_for_post(&state.pool, post.id, "category").await?,
            tags: content::terms_for_post(&state.pool, post.id, "tag").await?,
            fields: crate::types::fields_for(&state.pool, &post.post_type, Some(post.id)).await?,
            extra_terms: extra_terms(state, post.id).await?,
            comments: comments::list_approved(&state.pool, post.id).await?,
            comment_notice: view.notice,
            comment_error: view.error,
            comment_name: view.name.to_string(),
            comment_email: view.email.to_string(),
            comment_body: view.body.to_string(),
            reply_to: view.reply_to,
            site_title,
            menu_items: menus::public_nav(&state.pool, &format!("/{}", post.slug)).await?,
            chrome: settings::chrome(&state.pool).await?,
            featured_url: featured.0,
            featured_alt: featured.1,
            needs_password: locked,
            password_error,
            comments_open: discussion.comments_enabled && post.comments_open && !locked && !preview,
            view_path,
        },
        Some(&post),
    )
    .await?;
    let html = if preview {
        insert_preview_banner(html)
    } else {
        html
    };
    let mut response = if preview || post.password_protected() || has_comment_feedback {
        let mut resp = Html(html).into_response();
        resp.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        resp
    } else {
        cached_html(headers, html)
    };
    if preview {
        response.headers_mut().insert(
            header::HeaderName::from_static("x-robots-tag"),
            HeaderValue::from_static("noindex, nofollow"),
        );
    }
    if let Some(cookie) = set_cookie
        && let Ok(value) = cookie.parse()
    {
        response
            .headers_mut()
            .append(axum::http::header::SET_COOKIE, value);
    }
    Ok(response)
}

pub async fn category(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Response, AppError> {
    archive(
        state,
        &headers,
        "category",
        &slug,
        query.page.unwrap_or(1).max(1),
    )
    .await
}

pub async fn category_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((slug, page)): Path<(String, i64)>,
) -> Result<Response, AppError> {
    if page < 1 {
        return not_found(&state).await;
    }
    archive(state, &headers, "category", &slug, page).await
}

pub async fn tag(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<Response, AppError> {
    archive(
        state,
        &headers,
        "tag",
        &slug,
        query.page.unwrap_or(1).max(1),
    )
    .await
}

pub async fn tag_page(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path((slug, page)): Path<(String, i64)>,
) -> Result<Response, AppError> {
    if page < 1 {
        return not_found(&state).await;
    }
    archive(state, &headers, "tag", &slug, page).await
}

pub async fn uploads(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(path): Path<String>,
) -> Result<Response, AppError> {
    let Some(item) = media::open_upload(&state.pool, &state.data_dir, &path).await? else {
        return not_found(&state).await;
    };
    let bytes = match tokio::fs::read(&item.disk).await {
        Ok(bytes) => bytes,
        Err(_) => return not_found(&state).await,
    };
    let mime = HeaderValue::from_str(&item.mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = cached_bytes(&headers, mime, "public, max-age=31536000, immutable", bytes);
    if item.mime == "image/svg+xml" {
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
        );
    }
    Ok(response)
}

pub async fn feed(State(state): State<AppState>) -> Result<Response, AppError> {
    let site = settings::load(&state.pool).await?;
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_feed_posts(&state.pool, 20, &style).await?;
    Ok(rss_response(feed::rss(
        &site.title,
        &site.tagline,
        &state.public_url,
        "/",
        &posts,
    )))
}

pub async fn category_feed(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    term_feed(state, "category", &slug).await
}

pub async fn tag_feed(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    term_feed(state, "tag", &slug).await
}

async fn term_feed(state: AppState, taxonomy: &str, slug: &str) -> Result<Response, AppError> {
    let Some(term) = content::find_term(&state.pool, taxonomy, slug).await? else {
        return not_found(&state).await;
    };
    let site = settings::load(&state.pool).await?;
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_feed_for_term(&state.pool, taxonomy, slug, &style).await?;
    let title = format!("{} · {}", term.name, site.title);
    let path = format!("/{taxonomy}/{slug}");
    Ok(rss_response(feed::rss(
        &title,
        &site.tagline,
        &state.public_url,
        &path,
        &posts,
    )))
}

fn rss_response(xml: String) -> Response {
    (
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/rss+xml; charset=utf-8"),
        )],
        xml,
    )
        .into_response()
}

pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Html<String>, AppError> {
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::search_published(&state.pool, &query.q)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let html = SearchTemplate {
        site_title: settings::load(&state.pool).await?.title,
        query: query.q,
        menu_items: menus::public_nav(&state.pool, "/search").await?,
        posts,
        chrome: settings::chrome(&state.pool).await?,
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    let html = crate::visual::decorate(&state.pool, html, None).await?;
    Ok(Html(html))
}

pub fn error_page() -> Result<Html<String>, AppError> {
    let html = ErrorTemplate {
        site_title: settings::DEFAULT_TITLE.into(),
        menu_items: menus::fallback_nav(),
        chrome: crate::i18n::chrome("en", String::new()),
    }
    .render()
    .map_err(|e| AppError::Template(e.to_string()))?;
    Ok(Html(html))
}

async fn archive(
    state: AppState,
    headers: &axum::http::HeaderMap,
    taxonomy: &str,
    slug: &str,
    page: i64,
) -> Result<Response, AppError> {
    let Some(term) = content::find_term(&state.pool, taxonomy, slug).await? else {
        return not_found(&state).await;
    };
    let reading = settings::reading(&state.pool).await?;
    let per_page = reading.posts_per_page.max(1);
    let total = content::count_published_for_term(&state.pool, taxonomy, slug).await?;
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    if page > total_pages && total > 0 {
        return not_found(&state).await;
    }
    let offset = (page - 1) * per_page;
    let style = settings::permalink_style(&state.pool).await?;
    let posts =
        content::list_published_for_term_page(&state.pool, taxonomy, slug, per_page, offset)
            .await?
            .into_iter()
            .map(|post| home_post(post, &style))
            .collect();
    let heading = if taxonomy == "tag" {
        format!("Tag: {}", term.name)
    } else {
        format!("Category: {}", term.name)
    };
    let base_path = format!("/{taxonomy}/{slug}");
    let (prev_href, next_href) = page_links(&base_path, page, total_pages);
    let canonical_path = if page <= 1 {
        base_path.clone()
    } else {
        format!("{base_path}/page/{page}")
    };
    let html = render_public(
        &state,
        &["archive.html"],
        ArchiveTemplate {
            site_title: settings::load(&state.pool).await?.title,
            heading: heading.clone(),
            canonical_url: absolute(&state.public_url, &canonical_path),
            meta_description: heading,
            feed_path: format!("/{taxonomy}/{slug}/feed"),
            menu_items: menus::public_nav(&state.pool, &base_path).await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
            page,
            total_pages,
            prev_href,
            next_href,
        },
    )
    .await?;
    Ok(cached_html(headers, html))
}

async fn author_archive(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    login: &str,
    page: i64,
) -> Result<Response, AppError> {
    let Some(account) = crate::users::find_account_by_login(&state.pool, login).await? else {
        return not_found(state).await;
    };
    let reading = settings::reading(&state.pool).await?;
    let per_page = reading.posts_per_page.max(1);
    let total = content::count_published_for_author(&state.pool, account.id).await?;
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    if page > total_pages && total > 0 {
        return not_found(state).await;
    }
    let offset = (page - 1) * per_page;
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_published_for_author_page(&state.pool, account.id, per_page, offset)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let display = if account.display_name.trim().is_empty() {
        account.login.clone()
    } else {
        account.display_name
    };
    let heading = format!("Author: {display}");
    let base_path = format!("/author/{}", account.login);
    let (prev_href, next_href) = page_links(&base_path, page, total_pages);
    let canonical_path = if page <= 1 {
        base_path.clone()
    } else {
        format!("{base_path}/page/{page}")
    };
    let html = render_public(
        state,
        &["archive.html"],
        ArchiveTemplate {
            site_title: settings::load(&state.pool).await?.title,
            heading: heading.clone(),
            canonical_url: absolute(&state.public_url, &canonical_path),
            meta_description: heading,
            feed_path: "/feed".into(),
            menu_items: menus::public_nav(&state.pool, &base_path).await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
            page,
            total_pages,
            prev_href,
            next_href,
        },
    )
    .await?;
    Ok(cached_html(headers, html))
}

async fn date_archive(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    year: &str,
    month: Option<&str>,
    page: i64,
) -> Result<Response, AppError> {
    let (prefix, heading, base_path) = match month {
        Some(m) => (
            format!("{year}-{m}-"),
            format!("Archive: {year}-{m}"),
            format!("/{year}/{m}"),
        ),
        None => (
            format!("{year}-"),
            format!("Archive: {year}"),
            format!("/{year}"),
        ),
    };
    let reading = settings::reading(&state.pool).await?;
    let per_page = reading.posts_per_page.max(1);
    let total = content::count_published_for_date(&state.pool, &prefix).await?;
    if total == 0 {
        return not_found(state).await;
    }
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    if page > total_pages {
        return not_found(state).await;
    }
    let offset = (page - 1) * per_page;
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_published_for_date_page(&state.pool, &prefix, per_page, offset)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let (prev_href, next_href) = page_links(&base_path, page, total_pages);
    let canonical_path = if page <= 1 {
        base_path.clone()
    } else {
        format!("{base_path}/page/{page}")
    };
    let html = render_public(
        state,
        &["archive.html"],
        ArchiveTemplate {
            site_title: settings::load(&state.pool).await?.title,
            heading: heading.clone(),
            canonical_url: absolute(&state.public_url, &canonical_path),
            meta_description: heading,
            feed_path: "/feed".into(),
            menu_items: menus::public_nav(&state.pool, &base_path).await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
            page,
            total_pages,
            prev_href,
            next_href,
        },
    )
    .await?;
    Ok(cached_html(headers, html))
}

fn is_year(value: &str) -> bool {
    value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit())
}

fn is_month(value: &str) -> bool {
    value.len() == 2
        && value.bytes().all(|b| b.is_ascii_digit())
        && matches!(value.parse::<u8>(), Ok(1..=12))
}

fn absolute(public_url: &str, path: &str) -> String {
    format!("{}{path}", public_url.trim_end_matches('/'))
}

fn etag_for(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(bytes);
    let mut hex = String::with_capacity(18);
    hex.push('"');
    for b in &hash[..8] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex.push('"');
    hex
}

fn etag_matches(headers: &axum::http::HeaderMap, etag: &str) -> bool {
    headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|raw| {
            raw.split(',')
                .any(|part| part.trim() == etag || part.trim() == "*")
        })
}

fn cached_html(headers: &axum::http::HeaderMap, html: String) -> Response {
    let etag = etag_for(html.as_bytes());
    let cc = HeaderValue::from_static("public, max-age=0, must-revalidate");
    let etag_val =
        HeaderValue::from_str(&etag).unwrap_or_else(|_| HeaderValue::from_static("\"0\""));
    if etag_matches(headers, &etag) {
        return (
            StatusCode::NOT_MODIFIED,
            [(header::ETAG, etag_val), (header::CACHE_CONTROL, cc)],
        )
            .into_response();
    }
    let mut response = Html(html).into_response();
    response.headers_mut().insert(header::ETAG, etag_val);
    response.headers_mut().insert(header::CACHE_CONTROL, cc);
    response
}

fn cached_bytes(
    headers: &axum::http::HeaderMap,
    mime: HeaderValue,
    cache_control: &'static str,
    bytes: Vec<u8>,
) -> Response {
    let etag = etag_for(&bytes);
    let cc = HeaderValue::from_static(cache_control);
    let etag_val =
        HeaderValue::from_str(&etag).unwrap_or_else(|_| HeaderValue::from_static("\"0\""));
    if etag_matches(headers, &etag) {
        return (
            StatusCode::NOT_MODIFIED,
            [(header::ETAG, etag_val), (header::CACHE_CONTROL, cc)],
        )
            .into_response();
    }
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::ETAG, etag_val),
            (header::CACHE_CONTROL, cc),
        ],
        bytes,
    )
        .into_response()
}

pub async fn missing(State(state): State<AppState>) -> Result<Response, AppError> {
    not_found(&state).await
}

async fn not_found(state: &AppState) -> Result<Response, AppError> {
    let html = render_public(
        state,
        &["404.html"],
        NotFoundTemplate {
            site_title: settings::load(&state.pool).await?.title,
            menu_items: menus::public_nav(&state.pool, "").await?,
            chrome: settings::chrome(&state.pool).await?,
        },
    )
    .await?;
    Ok((StatusCode::NOT_FOUND, Html(html)).into_response())
}

async fn render_public<T: Template + serde::Serialize>(
    state: &AppState,
    names: &[&str],
    compiled: T,
) -> Result<String, AppError> {
    let active = crate::themes::active(&state.pool).await?;
    let html = if let Some(source) = crate::themes::theme_source(&state.themes_dir, &active, names)
    {
        crate::themes::render_source(&source, &compiled)?
    } else {
        compiled
            .render()
            .map_err(|e| AppError::Template(e.to_string()))?
    };
    crate::visual::decorate(&state.pool, html, None).await
}

async fn render_public_for<T: Template + serde::Serialize>(
    state: &AppState,
    names: &[&str],
    compiled: T,
    post: Option<&Post>,
) -> Result<String, AppError> {
    let active = crate::themes::active(&state.pool).await?;
    let html = if let Some(source) = crate::themes::theme_source(&state.themes_dir, &active, names)
    {
        crate::themes::render_source(&source, &compiled)?
    } else {
        compiled
            .render()
            .map_err(|e| AppError::Template(e.to_string()))?
    };
    crate::visual::decorate(&state.pool, html, post).await
}

fn home_post(post: Post, style: &str) -> HomePost {
    let excerpt = if post.password_protected() {
        "This post is password protected.".into()
    } else {
        post.excerpt.clone()
    };
    HomePost {
        title: post.title.clone(),
        href: content::permalink(style, &post),
        excerpt_html: markdown_to_html(&excerpt),
    }
}
