use std::collections::BTreeMap;

use crate::document::{self, Document, Node};
use crate::style;

#[derive(Clone, Debug, Default)]
pub struct LinkItem {
    pub label: String,
    pub href: String,
}

#[derive(Clone, Debug, Default)]
pub struct PostCard {
    pub title: String,
    pub href: String,
    pub excerpt: String,
    pub image: String,
}

#[derive(Clone, Debug, Default)]
pub struct RenderContext {
    pub post_id: i64,
    pub post_title: String,
    pub post_excerpt: String,
    pub post_content_html: String,
    pub featured_url: String,
    pub featured_alt: String,
    pub author_name: String,
    pub site_title: String,
    pub site_logo: String,
    pub prev_title: String,
    pub prev_href: String,
    pub next_title: String,
    pub next_href: String,
    pub comments_html: String,
    pub posts: Vec<PostCard>,
    pub categories: Vec<LinkItem>,
    pub pages: Vec<LinkItem>,
    pub tags: Vec<LinkItem>,
    pub menu: Vec<LinkItem>,
    pub archives: Vec<LinkItem>,
    pub globals: BTreeMap<String, Document>,
}

#[derive(Clone, Debug, Default)]
pub struct Rendered {
    pub html: String,
    pub css: String,
}

pub fn render(document: &Document, ctx: &RenderContext) -> Rendered {
    let mut css = String::from(".ve-doc{display:block}");
    let mut html = String::from("<div class=\"ve-doc\">");
    for node in &document.elements {
        render_node(node, ctx, &mut html, &mut css);
    }
    html.push_str("</div>");
    if let Some(bg) = document.settings.get("background")
        && style::allowed_value("background", bg)
        && !bg.is_empty()
    {
        css.push_str(&format!(".ve-doc{{background:{bg}}}"));
    }
    Rendered { html, css }
}

fn render_node(node: &Node, ctx: &RenderContext, html: &mut String, css: &mut String) {
    write_css(node, css);
    let motion = node
        .style
        .desktop
        .get("motion")
        .map(String::as_str)
        .unwrap_or("");
    let hide = hide_class(node);
    match node.kind.as_str() {
        "section" | "container" => {
            html.push_str(&format!(
                "<section class=\"ve-section ve-{} {} {}\" data-ve=\"{}\">",
                node.id,
                hide,
                motion_class(motion),
                node.id
            ));
            html.push_str("<div class=\"ve-row\">");
            for child in &node.children {
                render_node(child, ctx, html, css);
            }
            html.push_str("</div></section>");
        }
        "column" => {
            let width = document::setting(node, "width");
            let width = width.parse::<u8>().unwrap_or(100).clamp(10, 100);
            html.push_str(&format!(
                "<div class=\"ve-column ve-{} {} {}\" data-ve=\"{}\" data-width=\"{width}\">",
                node.id,
                hide,
                motion_class(motion),
                node.id
            ));
            for child in &node.children {
                render_node(child, ctx, html, css);
            }
            html.push_str("</div>");
        }
        "widget" => {
            html.push_str(&format!(
                "<div class=\"ve-widget ve-{} {} {}\" data-ve=\"{}\" data-widget=\"{}\">",
                node.id,
                hide,
                motion_class(motion),
                node.id,
                escape(&node.widget)
            ));
            html.push_str(&widget_html(node, ctx));
            html.push_str("</div>");
        }
        _ => {}
    }
}

fn widget_html(node: &Node, ctx: &RenderContext) -> String {
    if let Some(global_id) = node.settings.get("global_id")
        && let Some(global) = ctx.globals.get(global_id)
    {
        return render(global, ctx).html;
    }
    let text = dynamic(node, "text", ctx);
    match node.widget.as_str() {
        "heading" => {
            let tag = match document::setting(node, "tag") {
                "h1" | "h3" | "h4" | "h5" | "h6" => document::setting(node, "tag"),
                _ => "h2",
            };
            format!("<{tag}>{}</{tag}>", escape(&text))
        }
        "text" | "read-more" => format!("<div class=\"ve-text\">{}</div>", rich(&text)),
        "image" | "featured-image" | "site-logo" => {
            let src = if node.widget == "featured-image" {
                ctx.featured_url.clone()
            } else if node.widget == "site-logo" && document::setting(node, "src").is_empty() {
                ctx.site_logo.clone()
            } else {
                safe_url(document::setting(node, "src"))
            };
            let alt = if node.widget == "featured-image" {
                ctx.featured_alt.clone()
            } else {
                document::setting(node, "alt").to_string()
            };
            if src.is_empty() {
                String::new()
            } else {
                format!(
                    "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                    escape(&src),
                    escape(&alt)
                )
            }
        }
        "video" => video_html(document::setting(node, "src")),
        "button" => {
            let href = safe_url(document::setting(node, "href"));
            let label = if text.is_empty() { "Button".into() } else { text };
            format!(
                "<a class=\"ve-button\" href=\"{}\">{}</a>",
                escape(&href),
                escape(&label)
            )
        }
        "divider" => "<hr>".into(),
        "spacer" => {
            let size = document::setting(node, "size").parse::<u16>().unwrap_or(40).min(400);
            format!("<div class=\"ve-spacer ve-spacer-{size}\" aria-hidden=\"true\"></div>")
        }
        "maps" => {
            let query = escape(document::setting(node, "text"));
            format!(
                "<iframe class=\"ve-map\" title=\"Map\" loading=\"lazy\" referrerpolicy=\"no-referrer\" src=\"https://maps.google.com/maps?q={query}&output=embed\"></iframe>"
            )
        }
        "icon" => format!("<span class=\"ve-icon\" aria-hidden=\"true\">{}</span>", escape(&icon_glyph(document::setting(node, "icon")))),
        "image-box" => format!(
            "<figure class=\"ve-box\">{}<figcaption><strong>{}</strong><p>{}</p></figcaption></figure>",
            widget_html(&clone_widget(node, "image"), ctx),
            escape(&text),
            escape(document::setting(node, "body"))
        ),
        "icon-box" => format!(
            "<div class=\"ve-box\"><span class=\"ve-icon\" aria-hidden=\"true\">{}</span><strong>{}</strong><p>{}</p></div>",
            escape(&icon_glyph(document::setting(node, "icon"))),
            escape(&text),
            escape(document::setting(node, "body"))
        ),
        "icon-list" => list_html(document::setting(node, "items"), true),
        "gallery" | "carousel" | "media-carousel" | "portfolio" => gallery_html(node, ctx),
        "counter" => format!(
            "<p class=\"ve-counter\" data-counter=\"{}\"><span>0</span> <span>{}</span></p>",
            escape(document::setting(node, "number")),
            escape(&text)
        ),
        "progress" => {
            let value = document::setting(node, "number").parse::<u8>().unwrap_or(0).min(100);
            format!(
                "<div class=\"ve-progress\"><span>{}</span><progress max=\"100\" value=\"{value}\">{value}%</progress></div>",
                escape(&text)
            )
        }
        "testimonial" => format!(
            "<blockquote class=\"ve-quote\"><p>{}</p><footer>{}</footer></blockquote>",
            escape(document::setting(node, "body")),
            escape(&text)
        ),
        "tabs" => tabs_html(node),
        "accordion" | "toggle" => accordion_html(node),
        "social" | "share" => social_html(node, ctx),
        "alert" => format!(
            "<div class=\"ve-alert\" role=\"status\"><strong>{}</strong><p>{}</p></div>",
            escape(&text),
            escape(document::setting(node, "body"))
        ),
        "audio" => {
            let src = safe_url(document::setting(node, "src"));
            if src.is_empty() {
                String::new()
            } else {
                format!("<audio controls src=\"{}\"></audio>", escape(&src))
            }
        }
        "html" => ammonia::clean(document::setting(node, "html")),
        "anchor" => format!("<span id=\"{}\" class=\"ve-anchor\"></span>", escape(&safe_id(document::setting(node, "anchor")))),
        "rating" => {
            let value = document::setting(node, "number").parse::<u8>().unwrap_or(0).min(5);
            format!("<p class=\"ve-rating\" aria-label=\"{value} out of 5\">{}</p>", "★".repeat(value as usize))
        }
        "posts" => posts_html(ctx),
        "slides" | "testimonial-carousel" => slides_html(node),
        "form" => form_html(node, ctx),
        "price-table" => format!(
            "<div class=\"ve-price\"><h3>{}</h3><p class=\"ve-price-value\">{}</p><div>{}</div><a class=\"ve-button\" href=\"{}\">{}</a></div>",
            escape(&text),
            escape(document::setting(node, "price")),
            rich(document::setting(node, "body")),
            escape(&safe_url(document::setting(node, "href"))),
            escape(if document::setting(node, "label").is_empty() { "Choose" } else { document::setting(node, "label") })
        ),
        "price-list" => list_html(document::setting(node, "items"), false),
        "flip-box" => format!(
            "<div class=\"ve-flip\"><div class=\"ve-flip-front\"><strong>{}</strong></div><div class=\"ve-flip-back\"><p>{}</p></div></div>",
            escape(&text),
            escape(document::setting(node, "body"))
        ),
        "cta" => format!(
            "<div class=\"ve-cta\"><h3>{}</h3><p>{}</p><a class=\"ve-button\" href=\"{}\">{}</a></div>",
            escape(&text),
            escape(document::setting(node, "body")),
            escape(&safe_url(document::setting(node, "href"))),
            escape(if document::setting(node, "label").is_empty() { "Continue" } else { document::setting(node, "label") })
        ),
        "countdown" => format!(
            "<p class=\"ve-countdown\" data-countdown=\"{}\">{}</p>",
            escape(document::setting(node, "when")),
            escape(&text)
        ),
        "blockquote" => format!("<blockquote><p>{}</p></blockquote>", escape(&text)),
        "nav-menu" => links_html(&ctx.menu, "ve-menu"),
        "search" => "<search><form action=\"/search\" method=\"get\"><label for=\"ve-search\">Search</label><input id=\"ve-search\" type=\"search\" name=\"q\"><button type=\"submit\">Search</button></form></search>".into(),
        "categories" => links_html(&ctx.categories, "ve-terms"),
        "pages" => links_html(&ctx.pages, "ve-pages"),
        "tag-cloud" => links_html(&ctx.tags, "ve-tags"),
        "archives" => links_html(&ctx.archives, "ve-archives"),
        "rss" => "<p><a href=\"/feed\">RSS feed</a></p>".into(),
        "sidebar" => links_html(&ctx.pages, "ve-sidebar"),
        "site-title" => format!("<p class=\"ve-site-title\">{}</p>", escape(&ctx.site_title)),
        "page-title" | "post-title" => format!("<h1>{}</h1>", escape(&ctx.post_title)),
        "post-content" => format!("<div class=\"ve-text\">{}</div>", ctx.post_content_html),
        "post-excerpt" => format!("<p>{}</p>", escape(&ctx.post_excerpt)),
        "author-box" => format!("<p class=\"ve-author\">{}</p>", escape(&ctx.author_name)),
        "post-nav" => format!(
            "<nav class=\"ve-post-nav\" aria-label=\"Post navigation\"><a href=\"{}\">{}</a><a href=\"{}\">{}</a></nav>",
            escape(&ctx.prev_href),
            escape(&ctx.prev_title),
            escape(&ctx.next_href),
            escape(&ctx.next_title)
        ),
        "post-comments" => ctx.comments_html.clone(),
        _ => String::new(),
    }
}

fn write_css(node: &Node, css: &mut String) {
    let selector = format!(".ve-{}", node.id);
    let desktop = style::declarations(&node.style.desktop);
    if !desktop.is_empty() {
        css.push_str(&format!("{selector}{{{desktop}}}"));
    }
    let tablet = style::declarations(&node.style.tablet);
    if !tablet.is_empty() {
        css.push_str(&format!(
            "@media (max-width:1024px){{{selector}{{{tablet}}}}}"
        ));
    }
    let mobile = style::declarations(&node.style.mobile);
    if !mobile.is_empty() {
        css.push_str(&format!(
            "@media (max-width:767px){{{selector}{{{mobile}}}}}"
        ));
    }
    if node.kind == "column" {
        let width = document::setting(node, "width")
            .parse::<u8>()
            .unwrap_or(100)
            .clamp(10, 100);
        css.push_str(&format!("{selector}{{flex:1 1 {width}%}}"));
    }
    if node.widget == "spacer" {
        let size = document::setting(node, "size")
            .parse::<u16>()
            .unwrap_or(40)
            .min(400);
        css.push_str(&format!("{selector} .ve-spacer{{height:{size}px}}"));
    }
}

fn hide_class(node: &Node) -> String {
    let mut class = String::new();
    if node.style.desktop.get("hide").map(String::as_str) == Some("yes") {
        class.push_str(" ve-hide-desktop");
    }
    if node.style.tablet.get("hide").map(String::as_str) == Some("yes") {
        class.push_str(" ve-hide-tablet");
    }
    if node.style.mobile.get("hide").map(String::as_str) == Some("yes") {
        class.push_str(" ve-hide-mobile");
    }
    class
}

fn motion_class(motion: &str) -> &'static str {
    match motion {
        "fade" => "ve-motion-fade",
        "slide" => "ve-motion-slide",
        "zoom" => "ve-motion-zoom",
        _ => "",
    }
}

fn dynamic(node: &Node, key: &str, ctx: &RenderContext) -> String {
    match document::setting(node, "dynamic") {
        "post_title" => ctx.post_title.clone(),
        "post_excerpt" => ctx.post_excerpt.clone(),
        "site_title" => ctx.site_title.clone(),
        "author" => ctx.author_name.clone(),
        _ => document::setting(node, key).to_string(),
    }
}

fn video_html(src: &str) -> String {
    let src = src.trim();
    if let Some(id) = youtube_id(src) {
        return format!(
            "<iframe class=\"ve-video\" title=\"Video\" loading=\"lazy\" src=\"https://www.youtube-nocookie.com/embed/{id}\" allowfullscreen></iframe>"
        );
    }
    let safe = safe_url(src);
    if safe.is_empty() {
        String::new()
    } else {
        format!(
            "<video class=\"ve-video\" controls src=\"{}\"></video>",
            escape(&safe)
        )
    }
}

fn youtube_id(src: &str) -> Option<String> {
    let marker = if let Some(rest) = src.split("v=").nth(1) {
        rest
    } else if let Some(rest) = src.split("youtu.be/").nth(1) {
        rest
    } else {
        src.split("/embed/").nth(1)?
    };
    let id: String = marker
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(20)
        .collect();
    if id.len() >= 8 { Some(id) } else { None }
}

fn gallery_html(node: &Node, ctx: &RenderContext) -> String {
    let mut html = String::from("<div class=\"ve-gallery\">");
    if node.widget == "portfolio" {
        for post in &ctx.posts {
            html.push_str(&format!(
                "<a href=\"{}\"><img src=\"{}\" alt=\"\" loading=\"lazy\"><span>{}</span></a>",
                escape(&post.href),
                escape(&post.image),
                escape(&post.title)
            ));
        }
    } else {
        for line in document::setting(node, "items").lines() {
            let src = safe_url(line.trim());
            if !src.is_empty() {
                html.push_str(&format!(
                    "<img src=\"{}\" alt=\"\" loading=\"lazy\">",
                    escape(&src)
                ));
            }
        }
    }
    html.push_str("</div>");
    html
}

fn posts_html(ctx: &RenderContext) -> String {
    let mut html = String::from("<div class=\"ve-posts\">");
    for post in &ctx.posts {
        html.push_str(&format!(
            "<article><h3><a href=\"{}\">{}</a></h3><p>{}</p></article>",
            escape(&post.href),
            escape(&post.title),
            escape(&post.excerpt)
        ));
    }
    html.push_str("</div>");
    html
}

fn slides_html(node: &Node) -> String {
    let mut html = String::from("<div class=\"ve-slides\" data-slides>");
    for (index, line) in document::setting(node, "items").lines().enumerate() {
        let (left, right) = line.split_once('|').unwrap_or((line, ""));
        html.push_str(&format!(
            "<figure class=\"ve-slide\"{}><img src=\"{}\" alt=\"\"><figcaption>{}</figcaption></figure>",
            if index == 0 { "" } else { " hidden" },
            escape(&safe_url(left.trim())),
            escape(right.trim())
        ));
    }
    html.push_str("<button type=\"button\" data-slide-prev>Previous</button><button type=\"button\" data-slide-next>Next</button></div>");
    html
}

fn tabs_html(node: &Node) -> String {
    let mut html = String::from("<div class=\"ve-tabs\" data-tabs><div role=\"tablist\">");
    let items: Vec<(&str, &str)> = document::setting(node, "items")
        .lines()
        .filter_map(|line| line.split_once('|'))
        .collect();
    for (index, (title, _)) in items.iter().enumerate() {
        html.push_str(&format!(
            "<button type=\"button\" role=\"tab\" id=\"tab-{}-{index}\" aria-controls=\"panel-{}-{index}\" aria-selected=\"{}\">{}</button>",
            node.id,
            node.id,
            if index == 0 { "true" } else { "false" },
            escape(title)
        ));
    }
    html.push_str("</div>");
    for (index, (_, body)) in items.iter().enumerate() {
        html.push_str(&format!(
            "<div role=\"tabpanel\" id=\"panel-{}-{index}\" aria-labelledby=\"tab-{}-{index}\"{}>{}</div>",
            node.id,
            node.id,
            if index == 0 { "" } else { " hidden" },
            rich(body)
        ));
    }
    html.push_str("</div>");
    html
}

fn accordion_html(node: &Node) -> String {
    let mut html = String::from("<div class=\"ve-accordion\">");
    for line in document::setting(node, "items").lines() {
        let (title, body) = line.split_once('|').unwrap_or((line, ""));
        html.push_str(&format!(
            "<details{}><summary>{}</summary><div>{}</div></details>",
            if node.widget == "toggle" {
                ""
            } else {
                " name=\"ve-acc\""
            },
            escape(title),
            rich(body)
        ));
    }
    html.push_str("</div>");
    html
}

fn social_html(node: &Node, ctx: &RenderContext) -> String {
    let items = document::setting(node, "items");
    if node.widget == "share" && items.trim().is_empty() {
        let url = format!("/{}", "");
        let _ = url;
        return format!(
            "<p class=\"ve-social\"><a href=\"https://twitter.com/intent/tweet?text={}\">Share</a></p>",
            escape(&ctx.post_title)
        );
    }
    list_html(items, false)
}

fn form_html(node: &Node, ctx: &RenderContext) -> String {
    let mut html = format!(
        "<form class=\"ve-form\" method=\"post\" action=\"/visual/forms\"><input type=\"hidden\" name=\"post_id\" value=\"{}\"><input type=\"hidden\" name=\"element_id\" value=\"{}\">",
        ctx.post_id,
        escape(&node.id)
    );
    for (index, line) in document::setting(node, "items").lines().enumerate() {
        let mut parts = line.split('|');
        let kind = parts.next().unwrap_or("text");
        let label = parts.next().unwrap_or("Field");
        let name = parts.next().unwrap_or("field");
        let id = format!("ve-{}-{index}", node.id);
        html.push_str(&format!("<label for=\"{id}\">{}</label>", escape(label)));
        match kind {
            "textarea" => html.push_str(&format!(
                "<textarea id=\"{id}\" name=\"{}\" required></textarea>",
                escape(&safe_id(name))
            )),
            "email" => html.push_str(&format!(
                "<input id=\"{id}\" name=\"{}\" type=\"email\" autocomplete=\"email\" required>",
                escape(&safe_id(name))
            )),
            _ => html.push_str(&format!(
                "<input id=\"{id}\" name=\"{}\" type=\"text\" required>",
                escape(&safe_id(name))
            )),
        }
    }
    html.push_str("<button type=\"submit\">Send</button></form>");
    html
}

fn list_html(items: &str, icons: bool) -> String {
    let mut html = String::from("<ul class=\"ve-list\">");
    for line in items.lines() {
        let (left, right) = line.split_once('|').unwrap_or((line, ""));
        if right.starts_with("http") || right.starts_with('/') {
            html.push_str(&format!(
                "<li><a href=\"{}\">{}</a></li>",
                escape(&safe_url(right)),
                escape(left)
            ));
        } else if icons {
            html.push_str(&format!(
                "<li><span aria-hidden=\"true\">•</span> {}</li>",
                escape(left)
            ));
        } else {
            html.push_str(&format!(
                "<li><span>{}</span> <span>{}</span></li>",
                escape(left),
                escape(right)
            ));
        }
    }
    html.push_str("</ul>");
    html
}

fn links_html(items: &[LinkItem], class: &str) -> String {
    let mut html = format!("<ul class=\"{class}\">");
    for item in items {
        html.push_str(&format!(
            "<li><a href=\"{}\">{}</a></li>",
            escape(&item.href),
            escape(&item.label)
        ));
    }
    html.push_str("</ul>");
    html
}

fn clone_widget(node: &Node, widget: &str) -> Node {
    let mut copy = node.clone();
    copy.widget = widget.into();
    copy
}

fn rich(text: &str) -> String {
    let escaped = escape(text);
    let mut html = String::new();
    for (index, para) in escaped.split("\n\n").enumerate() {
        if index > 0 {
            html.push_str("<br>");
        }
        html.push_str("<p>");
        html.push_str(&para.replace('\n', "<br>"));
        html.push_str("</p>");
    }
    html
}

pub fn safe_url(raw: &str) -> String {
    let value = raw.trim();
    if value.starts_with('/') && !value.starts_with("//") {
        return value
            .chars()
            .filter(|c| !matches!(c, '"' | '\'' | '<' | '>' | ' '))
            .take(300)
            .collect();
    }
    if value.starts_with("https://") || value.starts_with("http://") || value.starts_with("mailto:")
    {
        return value
            .chars()
            .filter(|c| !matches!(c, '"' | '\'' | '<' | '>' | ' '))
            .take(500)
            .collect();
    }
    String::new()
}

fn safe_id(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(40)
        .collect()
}

fn icon_glyph(name: &str) -> String {
    match name {
        "star" => "★".into(),
        "check" => "✓".into(),
        "heart" => "♥".into(),
        _ => "●".into(),
    }
}

pub fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
