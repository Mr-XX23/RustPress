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
    menu_items: Vec<NavItem>,
    posts: Vec<HomePost>,
    chrome: Chrome,
}

#[derive(Template, serde::Serialize)]
#[template(path = "single.html")]
struct SingleTemplate {
    title: String,
    slug: String,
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
    feed_path: String,
    menu_items: Vec<NavItem>,
    posts: Vec<HomePost>,
    chrome: Chrome,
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
}

#[derive(Deserialize)]
pub struct CommentForm {
    author_name: String,
    author_email: String,
    body: String,
    #[serde(default)]
    parent_id: String,
}

pub async fn index(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_published_posts(&state.pool, 10)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let site = settings::load(&state.pool).await?;
    let html = render_public(
        &state,
        &["home.html"],
        IndexTemplate {
            site_title: site.title,
            site_tagline: site.tagline,
            menu_items: menus::public_nav(&state.pool, "/").await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
        },
    )
    .await?;
    Ok(Html(html))
}

pub async fn by_slug(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<CommentQuery>,
) -> Result<Response, AppError> {
    let Some(post) = content::find_published(&state.pool, &slug).await? else {
        return not_found(&state).await;
    };
    show_found(&state, &headers, post, query, format!("/{slug}")).await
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
    )
    .await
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
    if !post.comments_open || (post.password_protected() && !unlocked(&headers, &post)) {
        return not_found(&state).await;
    }
    let parent_id = form
        .parent_id
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0);
    match comments::submit(
        &state.pool,
        post.id,
        parent_id,
        &form.author_name,
        &form.author_email,
        &form.body,
    )
    .await
    {
        Ok(_) => Ok(see_other(&format!("/{slug}?comment=pending"))),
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

async fn render_single(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    post: Post,
    view: CommentView<'_>,
    view_path: String,
    password_error: String,
    set_cookie: Option<String>,
) -> Result<Response, AppError> {
    let locked = post.password_protected() && !unlocked(headers, &post);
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
    let html = render_public(
        state,
        names,
        SingleTemplate {
            title: post.title.clone(),
            slug: post.slug.clone(),
            body_html: if locked {
                String::new()
            } else {
                markdown_to_html(&post.body_markdown)
            },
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
            site_title: settings::load(&state.pool).await?.title,
            menu_items: menus::public_nav(&state.pool, &format!("/{}", post.slug)).await?,
            chrome: settings::chrome(&state.pool).await?,
            featured_url: featured.0,
            featured_alt: featured.1,
            needs_password: locked,
            password_error,
            comments_open: post.comments_open && !locked,
            view_path,
        },
    )
    .await?;
    let mut response = Html(html).into_response();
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
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    archive(state, "category", &slug).await
}

pub async fn tag(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    archive(state, "tag", &slug).await
}

pub async fn uploads(
    State(state): State<AppState>,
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
    Ok(([(header::CONTENT_TYPE, mime)], bytes).into_response())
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

async fn archive(state: AppState, taxonomy: &str, slug: &str) -> Result<Response, AppError> {
    let Some(term) = content::find_term(&state.pool, taxonomy, slug).await? else {
        return not_found(&state).await;
    };
    let style = settings::permalink_style(&state.pool).await?;
    let posts = content::list_published_for_term(&state.pool, taxonomy, slug)
        .await?
        .into_iter()
        .map(|post| home_post(post, &style))
        .collect();
    let heading = if taxonomy == "tag" {
        format!("Tag: {}", term.name)
    } else {
        format!("Category: {}", term.name)
    };
    let html = render_public(
        &state,
        &["archive.html"],
        ArchiveTemplate {
            site_title: settings::load(&state.pool).await?.title,
            heading,
            feed_path: format!("/{taxonomy}/{slug}/feed"),
            menu_items: menus::public_nav(&state.pool, &format!("/{taxonomy}/{slug}")).await?,
            posts,
            chrome: settings::chrome(&state.pool).await?,
        },
    )
    .await?;
    Ok(Html(html).into_response())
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
    if let Some(source) = crate::themes::theme_source(&state.themes_dir, &active, names) {
        return crate::themes::render_source(&source, &compiled);
    }
    compiled
        .render()
        .map_err(|e| AppError::Template(e.to_string()))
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
