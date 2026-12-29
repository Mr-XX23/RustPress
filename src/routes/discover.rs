use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::AppState;
use crate::content::{self, Post};
use crate::error::AppError;
use crate::settings;

#[derive(Deserialize)]
pub struct EmbedQuery {
    url: Option<String>,
}

pub async fn robots(State(state): State<AppState>) -> Result<Response, AppError> {
    let reading = settings::reading(&state.pool).await?;
    let body = if reading.discourage_search_engines {
        "User-agent: *\nDisallow: /\n".to_string()
    } else {
        format!(
            "User-agent: *\nDisallow: /admin/\nSitemap: {}\n",
            absolute(&state.public_url, "/sitemap.xml")
        )
    };
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        body,
    )
        .into_response())
}

pub async fn sitemap(State(state): State<AppState>) -> Result<Response, AppError> {
    let style = settings::permalink_style(&state.pool).await?;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for post_type in ["post", "page"] {
        for post in content::list_published(&state.pool, post_type).await? {
            let path = content::permalink(&style, &post);
            xml.push_str("<url><loc>");
            xml.push_str(&escape_xml(&absolute(&state.public_url, &path)));
            xml.push_str("</loc></url>\n");
        }
    }
    xml.push_str("</urlset>\n");
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    )
        .into_response())
}

pub async fn oembed(
    State(state): State<AppState>,
    Query(query): Query<EmbedQuery>,
) -> Result<Response, AppError> {
    let Some(url) = query
        .url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    else {
        return Ok(embed_status(StatusCode::BAD_REQUEST, "Missing url."));
    };
    let Some(path) = public_path(&state.public_url, url) else {
        return Ok(embed_status(StatusCode::NOT_FOUND, "Not found."));
    };
    let Some(post) = published_at_path(&state, &path).await? else {
        return Ok(embed_status(StatusCode::NOT_FOUND, "Not found."));
    };
    let body = serde_json::json!({
        "version": "1.0",
        "type": "link",
        "provider_name": "RustPress",
        "title": post.title,
        "url": absolute(&state.public_url, &path),
    })
    .to_string();
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response())
}

async fn published_at_path(state: &AppState, path: &str) -> Result<Option<Post>, AppError> {
    let style = settings::permalink_style(&state.pool).await?;
    for post_type in ["post", "page"] {
        for post in content::list_published(&state.pool, post_type).await? {
            if content::permalink(&style, &post) == path {
                return Ok(Some(post));
            }
        }
    }
    Ok(None)
}

fn public_path(public_url: &str, url: &str) -> Option<String> {
    let base = public_url.trim_end_matches('/');
    let path = if url == base {
        "/"
    } else if let Some(rest) = url.strip_prefix(base) {
        rest
    } else if url.starts_with('/') {
        url
    } else {
        return None;
    };
    let path = path.split(['?', '#']).next().unwrap_or(path);
    if path.starts_with('/') {
        Some(path.to_string())
    } else {
        None
    }
}

fn absolute(public_url: &str, path: &str) -> String {
    format!("{}{path}", public_url.trim_end_matches('/'))
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn embed_status(status: StatusCode, message: &str) -> Response {
    let body = serde_json::json!({ "error": message }).to_string();
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response()
}
