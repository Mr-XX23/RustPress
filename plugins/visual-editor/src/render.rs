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

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct CollectionItem {
    pub title: String,
    pub slug: String,
    pub href: String,
    pub excerpt: String,
    pub post_type: String,
    pub image: String,
    pub date: String,
    pub fields: BTreeMap<String, String>,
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
    pub collections: BTreeMap<String, Vec<CollectionItem>>,
    pub active_item: Option<CollectionItem>,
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
    pub layout: String,
    pub global_chrome: bool,
}

pub fn render(document: &Document, ctx: &RenderContext) -> Rendered {
    let mut css = String::from(".ve-doc{display:block}");
    css.push_str(&style::token_css(&document.tokens));
    let layout = if document.layout.is_empty() {
        "theme".to_string()
    } else {
        document.layout.clone()
    };
    let global_chrome = document.settings.get("global_chrome").map(String::as_str) == Some("yes");
    let mut html = format!(
        "<div class=\"ve-doc ve-mode-{} ve-layout-{layout}\">",
        if document.mode == "mobile" {
            "mobile"
        } else {
            "web"
        }
    );
    for node in &document.elements {
        render_node(node, ctx, &mut html, &mut css, true);
    }
    html.push_str("</div>");
    if let Some(bg) = document.settings.get("background")
        && style::allowed_value("background", bg)
        && !bg.is_empty()
    {
        css.push_str(&format!(".ve-doc{{background:{bg}}}"));
    }
    Rendered {
        html,
        css,
        layout,
        global_chrome,
    }
}

fn render_node(
    node: &Node,
    ctx: &RenderContext,
    html: &mut String,
    css: &mut String,
    emit_css: bool,
) {
    if emit_css {
        write_css(node, css);
    }
    let legacy_motion = node
        .style
        .desktop
        .get("motion")
        .map(String::as_str)
        .unwrap_or("");
    let hide = hide_class(node);
    let motion_classes = node.motion.classes(legacy_motion);
    let motion_attrs = node.motion.data_attrs(legacy_motion);
    match node.kind.as_str() {
        "section" => {
            html.push_str(&format!(
                "<section class=\"ve-section ve-{}{hide}{motion_classes}\" data-ve=\"{}\"{motion_attrs}>",
                node.id, node.id
            ));
            html.push_str("<div class=\"ve-row\">");
            for child in &node.children {
                render_node(child, ctx, html, css, emit_css);
            }
            html.push_str("</div></section>");
        }
        "container" => {
            let role = document::setting(node, "role");
            let collection = document::setting(node, "collection").trim();
            if matches!(role, "modal" | "drawer") {
                let dlg_id = format!("ve-dlg-{}", safe_id(&node.id));
                let side = if role == "drawer" && document::setting(node, "drawer_side") == "left" {
                    " ve-drawer-left"
                } else {
                    ""
                };
                let title = if node.name.trim().is_empty() {
                    if role == "drawer" { "Drawer" } else { "Modal" }
                } else {
                    node.name.trim()
                };
                html.push_str(&format!(
                    "<dialog class=\"ve-dialog ve-dialog-{role}{side}\" id=\"{dlg_id}\" data-dialog-role=\"{role}\" closedby=\"any\" aria-labelledby=\"{dlg_id}-title\"><div class=\"ve-dialog-surface ve-{}{hide}\" data-ve=\"{}\"><header class=\"ve-dialog-head\"><h1 id=\"{dlg_id}-title\" class=\"ve-dialog-title\">{}</h1><button type=\"button\" class=\"ve-dialog-close\" data-dialog-close autofocus aria-label=\"Close\">{}</button></header><div class=\"ve-dialog-body\">",
                    node.id,
                    node.id,
                    escape(title),
                    crate::icons::svg("x", 16)
                ));
                render_container_children(node, ctx, collection, html, css, emit_css);
                html.push_str("</div></div></dialog>");
                return;
            }
            if role == "carousel" {
                let mode = match document::setting(node, "carousel_mode") {
                    "marquee" | "center" => document::setting(node, "carousel_mode"),
                    _ => "snap",
                };
                let spv = match document::setting(node, "slides_per_view") {
                    "1" | "2" | "3" | "4" | "5" | "6" | "auto" => {
                        document::setting(node, "slides_per_view")
                    }
                    _ if mode == "center" => "1",
                    _ if mode == "marquee" => "auto",
                    _ => "3",
                };
                let align = if document::setting(node, "carousel_align") == "center" {
                    "center"
                } else {
                    "start"
                };
                let show_arrows = match document::setting(node, "show_arrows") {
                    "yes" => true,
                    "no" => false,
                    _ => mode != "marquee",
                };
                let show_dots = match document::setting(node, "show_dots") {
                    "yes" => true,
                    "no" => false,
                    _ => mode != "marquee",
                };
                let autoplay_ms = document::setting(node, "autoplay_ms")
                    .parse::<u32>()
                    .unwrap_or(0)
                    .min(20000);
                let label = if node.name.trim().is_empty() {
                    "Carousel"
                } else {
                    node.name.trim()
                };
                let coll_attr = if collection.is_empty() {
                    String::new()
                } else {
                    format!(" data-collection=\"{}\"", escape(collection))
                };
                html.push_str(&format!(
                    "<section class=\"ve-carousel ve-carousel-{mode} ve-car-cols-{spv} ve-car-align-{align} ve-{}{hide}{motion_classes}\" data-ve=\"{}\" data-carousel=\"{mode}\" data-autoplay=\"{autoplay_ms}\"{coll_attr} aria-roledescription=\"carousel\" aria-label=\"{}\"{motion_attrs}>",
                    node.id,
                    node.id,
                    escape(label)
                ));
                if show_arrows && mode != "marquee" {
                    html.push_str(&format!(
                        "<div class=\"ve-carousel-controls\"><button type=\"button\" class=\"ve-carousel-btn ve-carousel-prev\" data-direction=\"previous\" aria-label=\"Previous slide\">{}</button><button type=\"button\" class=\"ve-carousel-btn ve-carousel-next\" data-direction=\"next\" aria-label=\"Next slide\">{}</button></div>",
                        crate::icons::svg("chevron-left", 18),
                        crate::icons::svg("chevron-right", 18)
                    ));
                }
                if mode == "marquee" {
                    let mut track_items = String::new();
                    render_container_children(
                        node,
                        ctx,
                        collection,
                        &mut track_items,
                        css,
                        emit_css,
                    );
                    html.push_str("<div class=\"ve-marquee-viewport\"><div class=\"ve-marquee-track\"><div class=\"ve-marquee-group\">");
                    html.push_str(&track_items);
                    html.push_str("</div><div class=\"ve-marquee-group\" aria-hidden=\"true\">");
                    html.push_str(&track_items);
                    html.push_str("</div></div></div>");
                } else {
                    html.push_str("<div class=\"ve-carousel-track\" tabindex=\"0\" role=\"group\" aria-label=\"Slides\">");
                    render_carousel_slides(node, ctx, collection, html, css, emit_css);
                    html.push_str("</div>");
                    html.push_str(
                        "<p class=\"ve-sr-only\" role=\"status\" aria-live=\"polite\"></p>",
                    );
                    if show_dots {
                        html.push_str(
                            "<nav class=\"ve-carousel-dots\" aria-label=\"Choose a slide\"></nav>",
                        );
                    }
                }
                html.push_str("</section>");
                return;
            }
            if role == "sidebar" {
                let sb_id = format!("ve-sb-{}", safe_id(&node.id));
                let label = if node.name.trim().is_empty() {
                    "Navigation"
                } else {
                    node.name.trim()
                };
                html.push_str(&format!(
                    "<button type=\"button\" class=\"ve-sidebar-toggle\" data-sidebar-toggle=\"{sb_id}\" aria-expanded=\"false\" aria-controls=\"{sb_id}\">{}<span>Menu</span></button><div class=\"ve-sidebar-backdrop\" data-sidebar-backdrop=\"{sb_id}\" hidden></div><aside class=\"ve-container ve-sidebar ve-{}{hide}{motion_classes}\" id=\"{sb_id}\" data-ve=\"{}\" data-sidebar-drawer aria-label=\"{}\"{motion_attrs}><button type=\"button\" class=\"ve-sidebar-close\" data-sidebar-close=\"{sb_id}\" aria-label=\"Close menu\">{}</button>",
                    crate::icons::svg("menu", 16),
                    node.id,
                    node.id,
                    escape(label),
                    crate::icons::svg("x", 16)
                ));
                render_container_children(node, ctx, collection, html, css, emit_css);
                html.push_str("</aside>");
                return;
            }
            let coll_attr = if collection.is_empty() {
                String::new()
            } else {
                format!(" data-collection=\"{}\"", escape(collection))
            };
            html.push_str(&format!(
                "<div class=\"ve-container ve-{}{hide}{motion_classes}\" data-ve=\"{}\"{coll_attr}{motion_attrs}>",
                node.id, node.id
            ));
            render_container_children(node, ctx, collection, html, css, emit_css);
            html.push_str("</div>");
        }
        "column" => {
            let width = document::setting(node, "width");
            let width = width.parse::<u8>().unwrap_or(100).clamp(10, 100);
            html.push_str(&format!(
                "<div class=\"ve-column ve-{}{hide}{motion_classes}\" data-ve=\"{}\" data-width=\"{width}\"{motion_attrs}>",
                node.id, node.id
            ));
            for child in &node.children {
                render_node(child, ctx, html, css, emit_css);
            }
            html.push_str("</div>");
        }
        "widget" => {
            if node.widget == "progress" {
                let raw_num = interpolate(document::setting(node, "number"), ctx);
                let pct = raw_num.trim().parse::<u8>().unwrap_or(0).min(100);
                let rule = format!(".ve-progress-fill.ve-pct-{pct}{{width:{pct}%}}");
                if !css.contains(&rule) {
                    css.push_str(&rule);
                }
            }
            html.push_str(&format!(
                "<div class=\"ve-widget ve-{}{hide}{motion_classes}\" data-ve=\"{}\" data-widget=\"{}\"{motion_attrs}>",
                node.id,
                node.id,
                escape(&node.widget)
            ));
            html.push_str(&widget_html(node, ctx));
            html.push_str("</div>");
        }
        _ => {}
    }
}

fn render_container_children(
    node: &Node,
    ctx: &RenderContext,
    collection: &str,
    html: &mut String,
    css: &mut String,
    emit_css: bool,
) {
    if collection.is_empty() {
        for child in &node.children {
            render_node(child, ctx, html, css, emit_css);
        }
        return;
    }
    let limit = document::setting(node, "limit")
        .parse::<usize>()
        .unwrap_or(12)
        .clamp(1, 50);
    let items: &[CollectionItem] = ctx
        .collections
        .get(collection)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if items.is_empty() {
        html.push_str("<p class=\"ve-empty-collection\">No published items yet.</p>");
        return;
    }
    for (idx, item) in items.iter().take(limit).enumerate() {
        let mut loop_ctx = ctx.clone();
        loop_ctx.active_item = Some(item.clone());
        let child_css = emit_css && idx == 0;
        for child in &node.children {
            render_node(child, &loop_ctx, html, css, child_css);
        }
    }
}

fn render_carousel_slides(
    node: &Node,
    ctx: &RenderContext,
    collection: &str,
    html: &mut String,
    css: &mut String,
    emit_css: bool,
) {
    if collection.is_empty() {
        let total = node.children.len();
        for (idx, child) in node.children.iter().enumerate() {
            let pos = idx + 1;
            html.push_str(&format!(
                "<div class=\"ve-carousel-slide\" role=\"group\" aria-roledescription=\"slide\" aria-label=\"{pos} of {total}\" data-marker-name=\"Go to slide {pos}\">"
            ));
            render_node(child, ctx, html, css, emit_css);
            html.push_str("</div>");
        }
        return;
    }
    let limit = document::setting(node, "limit")
        .parse::<usize>()
        .unwrap_or(12)
        .clamp(1, 50);
    let items: &[CollectionItem] = ctx
        .collections
        .get(collection)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let total = items.len().min(limit);
    if total == 0 {
        html.push_str("<p class=\"ve-empty-collection\">No published items yet.</p>");
        return;
    }
    for (idx, item) in items.iter().take(limit).enumerate() {
        let pos = idx + 1;
        let mut loop_ctx = ctx.clone();
        loop_ctx.active_item = Some(item.clone());
        let child_css = emit_css && idx == 0;
        html.push_str(&format!(
            "<div class=\"ve-carousel-slide\" role=\"group\" aria-roledescription=\"slide\" aria-label=\"{pos} of {total}\" data-marker-name=\"Go to slide {pos}\">"
        ));
        for child in &node.children {
            render_node(child, &loop_ctx, html, css, child_css);
        }
        html.push_str("</div>");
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
                ctx.active_item
                    .as_ref()
                    .map(|i| i.image.clone())
                    .unwrap_or_else(|| ctx.featured_url.clone())
            } else if node.widget == "site-logo" && document::setting(node, "src").is_empty() {
                ctx.site_logo.clone()
            } else {
                safe_url(&interpolate(document::setting(node, "src"), ctx))
            };
            let alt = if node.widget == "featured-image" {
                ctx.active_item
                    .as_ref()
                    .map(|i| i.title.clone())
                    .unwrap_or_else(|| ctx.featured_alt.clone())
            } else {
                interpolate(document::setting(node, "alt"), ctx)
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
            let action = document::setting(node, "action");
            let target = safe_id(document::setting(node, "target"));
            let raw_href = interpolate(document::setting(node, "href"), ctx);
            let href = safe_url(&raw_href);
            let href = if href.is_empty() { "#".into() } else { href };
            let variant = match document::setting(node, "variant") {
                "secondary" | "outline" | "ghost" | "white" => document::setting(node, "variant"),
                _ => "primary",
            };
            let icon_name = document::setting(node, "icon");
            let icon_html = if icon_name.is_empty() {
                String::new()
            } else {
                crate::icons::svg(icon_name, 16)
            };
            let label = if text.is_empty() && icon_name.is_empty() {
                "Button".into()
            } else {
                text
            };
            let label_html = if label.is_empty() {
                String::new()
            } else {
                format!("<span>{}</span>", escape(&label))
            };
            let aria = if label.is_empty() && !icon_name.is_empty() {
                format!(" aria-label=\"{}\"", escape(icon_name))
            } else {
                String::new()
            };
            match action {
                "open-dialog" if !target.is_empty() => format!(
                    "<button type=\"button\" class=\"ve-button ve-btn-{variant}\" command=\"show-modal\" commandfor=\"ve-dlg-{target}\" data-open-dialog=\"{target}\"{aria}>{icon_html}{label_html}</button>"
                ),
                "close-dialog" => format!(
                    "<button type=\"button\" class=\"ve-button ve-btn-{variant}\" data-dialog-close{aria}>{icon_html}{label_html}</button>"
                ),
                "toggle-sidebar" if !target.is_empty() => format!(
                    "<button type=\"button\" class=\"ve-button ve-btn-{variant}\" data-sidebar-toggle=\"ve-sb-{target}\" aria-controls=\"ve-sb-{target}\" aria-expanded=\"false\"{aria}>{icon_html}{label_html}</button>"
                ),
                _ => format!(
                    "<a class=\"ve-button ve-btn-{variant}\" href=\"{}\"{aria}>{icon_html}{label_html}</a>",
                    escape(&href),
                ),
            }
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
        "icon" => {
            let icon_name = document::setting(node, "icon");
            let size = document::setting(node, "size")
                .parse::<u16>()
                .unwrap_or(18)
                .clamp(10, 48);
            format!(
                "<span class=\"ve-icon-box\">{}</span>",
                crate::icons::svg(if icon_name.is_empty() { "sparkles" } else { icon_name }, size)
            )
        }
        "badge" => format!(
            "<span class=\"ve-badge\">{}</span>",
            escape(if text.is_empty() { "Badge" } else { &text })
        ),
        "sparkline" => {
            let raw_vals = document::setting(node, "items");
            let count = if raw_vals.trim().is_empty() {
                10
            } else {
                raw_vals
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| s.trim().parse::<u16>().is_ok())
                    .take(24)
                    .count()
            };
            let label = document::setting(node, "label");
            let bars = "<span class=\"ve-spark-bar\"></span>".repeat(count);
            let label_html = if label.is_empty() {
                String::new()
            } else {
                format!("<span class=\"ve-spark-label\">{}</span>", escape(label))
            };
            format!("<div class=\"ve-sparkline\"><div class=\"ve-spark-bars\">{bars}</div>{label_html}</div>")
        }
        "timeline" => {
            let raw = document::setting(node, "items");
            let mut out = String::from("<ul class=\"ve-timeline\">");
            let lines: Vec<&str> = if raw.trim().is_empty() {
                vec![
                    "#10b981|9:02 AM|Co-founder ran 3 times via MCP",
                    "#3e4fd4|10:40 AM|Rohan persona set · 15 skills attached",
                ]
            } else {
                raw.lines().filter(|l| !l.trim().is_empty()).collect()
            };
            for line in lines {
                let parts: Vec<&str> = line.split('|').collect();
                let (time, msg) = match parts.as_slice() {
                    [_, t, m, ..] => (t.trim(), m.trim()),
                    [t, m] => (t.trim(), m.trim()),
                    [m] => ("", m.trim()),
                    _ => continue,
                };
                out.push_str(&format!(
                    "<li class=\"ve-tl-item\"><span class=\"ve-tl-rail\"><span class=\"ve-tl-dot\"></span></span><div class=\"ve-tl-body\"><span class=\"ve-tl-time\">{}</span><span class=\"ve-tl-msg\">{}</span></div></li>",
                    escape(time),
                    escape(msg)
                ));
            }
            out.push_str("</ul>");
            out
        }
        "avatar" => {
            let raw_initials = interpolate(document::setting(node, "initials"), ctx);
            let initials = if raw_initials.trim().is_empty() {
                text.chars()
                    .next()
                    .map(|c| c.to_ascii_uppercase().to_string())
                    .unwrap_or_else(|| "U".into())
            } else {
                raw_initials.trim().chars().take(2).collect()
            };
            let sub = interpolate(document::setting(node, "body"), ctx);
            let sub_html = if sub.is_empty() {
                String::new()
            } else {
                format!("<span class=\"ve-avatar-sub\">{}</span>", escape(&sub))
            };
            format!(
                "<div class=\"ve-avatar-row\"><span class=\"ve-avatar-circle\">{}</span><div class=\"ve-avatar-meta\"><strong>{}</strong>{sub_html}</div></div>",
                escape(&initials),
                escape(&text)
            )
        }
        "filter-chips" => {
            let raw = document::setting(node, "items");
            let items: Vec<&str> = if raw.trim().is_empty() {
                vec!["All", "Published", "Draft", "Archived"]
            } else {
                raw.split(|c| c == ',' || c == '\n')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect()
            };
            let variant = if document::setting(node, "variant") == "pills" {
                " data-variant=\"pills\""
            } else {
                ""
            };
            let filter_target = safe_id(document::setting(node, "filter_target"));
            let target_attr = if filter_target.is_empty() {
                String::new()
            } else {
                format!(" data-filter-target=\"{}\"", escape(&filter_target))
            };
            let mut out = format!(
                "<div class=\"ve-filter-chips\" data-filter-chips{variant}{target_attr} role=\"tablist\">"
            );
            for (idx, item) in items.into_iter().enumerate() {
                out.push_str(&format!(
                    "<button type=\"button\" class=\"ve-filter-chip{}\" role=\"tab\" aria-selected=\"{}\">{}</button>",
                    if idx == 0 { " is-active" } else { "" },
                    if idx == 0 { "true" } else { "false" },
                    escape(item)
                ));
            }
            out.push_str("</div>");
            out
        }
        "card" => {
            let card_src = safe_url(&interpolate(document::setting(node, "src"), ctx));
            let card_body = interpolate(document::setting(node, "body"), ctx);
            let card_label = interpolate(document::setting(node, "label"), ctx);
            let card_href = safe_url(&interpolate(document::setting(node, "href"), ctx));
            format!(
                "<div class=\"ve-card\">{}<h3>{}</h3><p>{}</p>{}</div>",
                if card_src.is_empty() {
                    String::new()
                } else {
                    format!(
                        "<img src=\"{}\" alt=\"{}\" loading=\"lazy\">",
                        escape(&card_src),
                        escape(&text)
                    )
                },
                escape(&text),
                escape(&card_body),
                if card_label.is_empty() {
                    String::new()
                } else {
                    format!(
                        "<a class=\"ve-button\" href=\"{}\">{}</a>",
                        escape(if card_href.is_empty() { "#" } else { &card_href }),
                        escape(&card_label)
                    )
                }
            )
        }
        "app-bar" => format!(
            "<header class=\"ve-app-bar\"><strong>{}</strong>{}</header>",
            escape(if text.is_empty() { "App" } else { &text }),
            if document::setting(node, "label").is_empty() {
                String::new()
            } else {
                format!(
                    "<a class=\"ve-app-bar-action\" href=\"{}\">{}</a>",
                    escape(&safe_url(document::setting(node, "href"))),
                    escape(document::setting(node, "label"))
                )
            }
        ),
        "bottom-nav" => {
            let items = document::setting(node, "items");
            let mut html = String::from("<nav class=\"ve-bottom-nav\" aria-label=\"App navigation\">");
            let lines: Vec<&str> = if items.trim().is_empty() {
                vec!["Home|/", "Explore|/explore", "Saved|/saved", "Profile|/profile"]
            } else {
                items.lines().filter(|l| !l.trim().is_empty()).collect()
            };
            for (idx, line) in lines.into_iter().enumerate() {
                let parts: Vec<&str> = line.split('|').collect();
                let label = parts.first().copied().unwrap_or("").trim();
                let raw_href = parts.get(1).copied().unwrap_or("#").trim();
                let icon_name = parts.get(2).copied().unwrap_or("").trim();
                let active_flag = parts.get(3).copied().unwrap_or("").trim();
                let is_active = active_flag == "1" || active_flag == "true" || (active_flag.is_empty() && idx == 0 && !icon_name.is_empty());
                let href = safe_url(raw_href);
                let href = if href.is_empty() { "#".into() } else { href };
                let icon_html = if icon_name.is_empty() {
                    String::new()
                } else {
                    crate::icons::svg(icon_name, 22)
                };
                let label_html = if label.is_empty() {
                    String::new()
                } else {
                    format!("<span>{}</span>", escape(label))
                };
                let aria = if label.is_empty() && !icon_name.is_empty() {
                    format!(" aria-label=\"{}\"", escape(icon_name))
                } else {
                    String::new()
                };
                let active_cls = if is_active { " class=\"is-active\"" } else { "" };
                html.push_str(&format!(
                    "<a{active_cls} href=\"{}\"{aria}>{icon_html}{label_html}</a>",
                    escape(&href),
                ));
            }
            html.push_str("</nav>");
            html
        }
        "input" => {
            let label_html = if text.trim().is_empty() {
                String::new()
            } else {
                format!("<span class=\"ve-input-label\">{}</span>", escape(&text))
            };
            let icon_name = document::setting(node, "icon");
            let icon_html = if icon_name.is_empty() {
                String::new()
            } else {
                format!("<span class=\"ve-input-icon\">{}</span>", crate::icons::svg(icon_name, 14))
            };
            let kbd = document::setting(node, "kbd");
            let kbd_html = if kbd.is_empty() {
                String::new()
            } else {
                format!("<kbd class=\"ve-input-kbd\">{}</kbd>", escape(kbd))
            };
            let raw_target = document::setting(node, "filter_target").trim();
            let filter_target = if !raw_target.is_empty() {
                safe_id(raw_target)
            } else if icon_name == "search" {
                "auto".into()
            } else {
                String::new()
            };
            let input_type = if !filter_target.is_empty() || icon_name == "search" {
                "search"
            } else {
                "text"
            };
            let filter_attr = if filter_target.is_empty() {
                String::new()
            } else {
                format!(" data-live-search=\"{}\"", escape(&filter_target))
            };
            let kbd_attr = if kbd.is_empty() {
                String::new()
            } else {
                format!(" data-kbd=\"{}\"", escape(kbd))
            };
            format!(
                "<label class=\"ve-input-field\">{label_html}<span class=\"ve-input-wrap\">{icon_html}<input type=\"{input_type}\" placeholder=\"{}\"{filter_attr}{kbd_attr}>{kbd_html}</span></label>",
                escape(document::setting(node, "body"))
            )
        }
        "switch" => format!(
            "<label class=\"ve-switch-field\"><span>{}</span><input type=\"checkbox\"></label>",
            escape(if text.is_empty() { "Enable option" } else { &text })
        ),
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
            let raw_num = interpolate(document::setting(node, "number"), ctx);
            let pct = raw_num.trim().parse::<u8>().unwrap_or(0).min(100);
            let right = interpolate(document::setting(node, "label_right"), ctx);
            let head_html = if text.is_empty() && right.is_empty() {
                String::new()
            } else {
                format!(
                    "<div class=\"ve-progress-head\"><span>{}</span><span>{}</span></div>",
                    escape(&text),
                    escape(&right)
                )
            };
            let sub = interpolate(document::setting(node, "body"), ctx);
            let sub_html = if sub.is_empty() {
                String::new()
            } else {
                format!("<span class=\"ve-progress-sub\">{}</span>", escape(&sub))
            };
            format!(
                "<div class=\"ve-progress\">{head_html}<div class=\"ve-progress-track\"><div class=\"ve-progress-fill ve-pct-{pct}\"></div></div>{sub_html}</div>"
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
        "pledge" => pledge_html(node, ctx),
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

fn inner_selector(node: &Node) -> Option<&'static str> {
    if node.kind != "widget" {
        return None;
    }
    match node.widget.as_str() {
        "button" => Some(" .ve-button"),
        "badge" => Some(" .ve-badge"),
        "icon" => Some(" .ve-icon-box"),
        "bottom-nav" => Some(" .ve-bottom-nav"),
        "input" => Some(" .ve-input-wrap"),
        _ => None,
    }
}

fn emit_split_css(
    selector: &str,
    inner_suffix: Option<&str>,
    widget: &str,
    map: &BTreeMap<String, String>,
    extra_outer: &str,
    css: &mut String,
) {
    let (outer_map, inner_map) = style::split_widget_style(widget, map);
    let mut outer_decl = style::declarations(&outer_map);
    outer_decl.push_str(extra_outer);
    if !outer_decl.is_empty() {
        css.push_str(&format!("{selector}{{{outer_decl}}}"));
    }
    if let Some(suffix) = inner_suffix {
        let inner_decl = style::declarations(&inner_map);
        if !inner_decl.is_empty() {
            css.push_str(&format!("{selector}{suffix}{{{inner_decl}}}"));
        }
    }
}

fn write_css(node: &Node, css: &mut String) {
    let selector = format!(".ve-{}", node.id);
    let inner = inner_selector(node);
    let motion_vars = node.motion.css_vars();
    emit_split_css(
        &selector,
        inner,
        &node.widget,
        &node.style.desktop,
        &motion_vars,
        css,
    );

    let mut tablet_buf = String::new();
    emit_split_css(
        &selector,
        inner,
        &node.widget,
        &node.style.tablet,
        "",
        &mut tablet_buf,
    );
    if !tablet_buf.is_empty() {
        css.push_str(&format!("@media (max-width:1024px){{{tablet_buf}}}"));
    }
    let mut mobile_buf = String::new();
    emit_split_css(
        &selector,
        inner,
        &node.widget,
        &node.style.mobile,
        "",
        &mut mobile_buf,
    );
    if !mobile_buf.is_empty() {
        css.push_str(&format!("@media (max-width:767px){{{mobile_buf}}}"));
    }
    emit_split_css(
        &format!("{selector}:hover"),
        inner,
        &node.widget,
        &node.states.hover,
        "",
        css,
    );
    emit_split_css(
        &format!("{selector}:focus-within"),
        inner,
        &node.widget,
        &node.states.focus,
        "",
        css,
    );
    emit_split_css(
        &format!("{selector}:active"),
        inner,
        &node.widget,
        &node.states.active,
        "",
        css,
    );
    let custom_kf = node.motion.custom_css_rule(&node.id);
    if !custom_kf.is_empty() {
        css.push_str(&custom_kf);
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
    match node.widget.as_str() {
        "progress" => {
            let fill = safe_color_or(
                document::setting(node, "fill_color"),
                "var(--rusto-primary, #3e4fd4)",
            );
            let track = safe_color_or(document::setting(node, "track_color"), "#e1e3ee");
            css.push_str(&format!(
                "{selector} .ve-progress-track{{background:{track}}}{selector} .ve-progress-fill{{background:{fill}}}"
            ));
        }
        "sparkline" => {
            let raw_vals = document::setting(node, "items");
            let vals: Vec<u16> = if raw_vals.trim().is_empty() {
                vec![4, 6, 3, 10, 5, 8, 4, 12, 6, 14]
            } else {
                raw_vals
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter_map(|s| s.trim().parse::<u16>().ok())
                    .take(24)
                    .collect()
            };
            let accent = safe_color_or(document::setting(node, "accent"), "#3e4fd4");
            let max_v = vals.iter().copied().max().unwrap_or(14).max(1);
            for (idx, v) in vals.into_iter().enumerate() {
                let h = ((v as f32 / max_v as f32) * 16.0).round().clamp(3.0, 18.0) as u16;
                let bg = if v * 10 >= max_v * 6 {
                    accent.as_str()
                } else {
                    "#e4e6ee"
                };
                css.push_str(&format!(
                    "{selector} .ve-spark-bar:nth-child({}){{height:{h}px;background:{bg}}}",
                    idx + 1
                ));
            }
        }
        "timeline" => {
            let raw = document::setting(node, "items");
            let lines: Vec<&str> = if raw.trim().is_empty() {
                vec![
                    "#10b981|9:02 AM|Co-founder ran 3 times via MCP",
                    "#3e4fd4|10:40 AM|Rohan persona set · 15 skills attached",
                ]
            } else {
                raw.lines().filter(|l| !l.trim().is_empty()).collect()
            };
            for (idx, line) in lines.into_iter().enumerate() {
                let dot = match line.split('|').collect::<Vec<_>>().as_slice() {
                    [c, _, _, ..] => safe_color_or(c.trim(), "#3e4fd4"),
                    _ => "#3e4fd4".to_string(),
                };
                css.push_str(&format!(
                    "{selector} .ve-tl-item:nth-child({}) .ve-tl-dot{{background:{dot}}}",
                    idx + 1
                ));
            }
        }
        "avatar" => {
            let bg = safe_color_or(document::setting(node, "bg"), "#eef0fc");
            let fg = safe_color_or(document::setting(node, "color"), "#3e4fd4");
            css.push_str(&format!(
                "{selector} .ve-avatar-circle{{background:{bg};color:{fg}}}"
            ));
        }
        _ => {}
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

fn dynamic(node: &Node, key: &str, ctx: &RenderContext) -> String {
    let binding = document::setting(node, "dynamic");
    if let Some(item) = &ctx.active_item {
        match binding {
            "item_title" => return item.title.clone(),
            "item_excerpt" => return item.excerpt.clone(),
            "item_href" => return item.href.clone(),
            "item_slug" => return item.slug.clone(),
            "item_type" => return item.post_type.clone(),
            "item_date" => return item.date.clone(),
            "item_image" => return item.image.clone(),
            other if other.starts_with("field:") => {
                let field_key = other.trim_start_matches("field:");
                return item.fields.get(field_key).cloned().unwrap_or_default();
            }
            _ => {}
        }
    }
    match binding {
        "post_title" => ctx.post_title.clone(),
        "post_excerpt" => ctx.post_excerpt.clone(),
        "site_title" => ctx.site_title.clone(),
        "author" => ctx.author_name.clone(),
        _ => interpolate(document::setting(node, key), ctx),
    }
}

fn interpolate(raw: &str, ctx: &RenderContext) -> String {
    let Some(item) = &ctx.active_item else {
        return raw.to_string();
    };
    if !raw.contains("{{") {
        return raw.to_string();
    }
    let mut out = raw
        .replace("{{title}}", &item.title)
        .replace("{{excerpt}}", &item.excerpt)
        .replace("{{href}}", &item.href)
        .replace("{{slug}}", &item.slug)
        .replace("{{type}}", &item.post_type)
        .replace("{{date}}", &item.date)
        .replace("{{image}}", &item.image);
    for (k, v) in &item.fields {
        let token = format!("{{{{field.{k}}}}}");
        if out.contains(&token) {
            out = out.replace(&token, v);
        }
    }
    out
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
    let layout = if document::setting(node, "form_layout") == "grid" {
        " ve-form-grid"
    } else {
        ""
    };
    let submit_label = document::setting(node, "label");
    let submit_label = if submit_label.trim().is_empty() {
        "Send Message"
    } else {
        submit_label.trim()
    };
    let success_msg = document::setting(node, "body");
    let success_attr = if success_msg.trim().is_empty() {
        String::new()
    } else {
        format!(" data-success-msg=\"{}\"", escape(success_msg.trim()))
    };
    let mut html = format!(
        "<form class=\"ve-form{layout}\" method=\"post\" action=\"/visual/forms\" data-ve-form{success_attr}><input type=\"hidden\" name=\"post_id\" value=\"{}\"><input type=\"hidden\" name=\"element_id\" value=\"{}\">",
        ctx.post_id,
        escape(&node.id)
    );
    for (index, raw_line) in document::setting(node, "items").lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('|');
        let raw_kind = parts.next().unwrap_or("text").trim();
        let label = parts.next().unwrap_or("Field").trim();
        let name = safe_id(parts.next().unwrap_or("field").trim());
        let name = if name.is_empty() {
            format!("field_{index}")
        } else {
            name
        };
        let placeholder = parts.next().unwrap_or("").trim();
        let ph_attr = if placeholder.is_empty() {
            String::new()
        } else {
            format!(" placeholder=\"{}\"", escape(placeholder))
        };
        let (kind, required_attr) = if let Some(stripped) = raw_kind.strip_suffix('?') {
            (stripped, "")
        } else {
            (raw_kind, " required")
        };
        let id = format!("ve-{}-{index}", node.id);
        if kind == "checkbox" {
            html.push_str(&format!(
                "<label class=\"ve-form-check ve-form-span-full\" for=\"{id}\"><input id=\"{id}\" name=\"{}\" type=\"checkbox\" value=\"yes\"{required_attr}><span>{}</span></label>",
                escape(&name),
                escape(label)
            ));
            continue;
        }
        if let Some(opts) = kind.strip_prefix("select:") {
            html.push_str(&format!(
                "<div class=\"ve-form-field\"><label for=\"{id}\">{}</label><select id=\"{id}\" name=\"{}\"{required_attr}>",
                escape(label),
                escape(&name)
            ));
            for opt in opts.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                html.push_str(&format!(
                    "<option value=\"{}\">{}</option>",
                    escape(opt),
                    escape(opt)
                ));
            }
            html.push_str("</select></div>");
            continue;
        }
        let span_cls = if kind == "textarea" {
            " ve-form-span-full"
        } else {
            ""
        };
        html.push_str(&format!(
            "<div class=\"ve-form-field{span_cls}\"><label for=\"{id}\">{}</label>",
            escape(label)
        ));
        match kind {
            "textarea" => html.push_str(&format!(
                "<textarea id=\"{id}\" name=\"{}\" rows=\"4\"{ph_attr}{required_attr}></textarea>",
                escape(&name)
            )),
            "email" => html.push_str(&format!(
                "<input id=\"{id}\" name=\"{}\" type=\"email\" autocomplete=\"email\"{ph_attr}{required_attr}>",
                escape(&name)
            )),
            "tel" => html.push_str(&format!(
                "<input id=\"{id}\" name=\"{}\" type=\"tel\" autocomplete=\"tel\"{ph_attr}{required_attr}>",
                escape(&name)
            )),
            _ => html.push_str(&format!(
                "<input id=\"{id}\" name=\"{}\" type=\"text\"{ph_attr}{required_attr}>",
                escape(&name)
            )),
        }
        html.push_str("</div>");
    }
    html.push_str(&format!(
        "<div class=\"ve-form-actions ve-form-span-full\"><button type=\"submit\" class=\"ve-form-submit\">{}</button></div><p class=\"ve-form-status ve-form-span-full\" role=\"status\" aria-live=\"polite\" hidden></p></form>",
        escape(submit_label)
    ));
    html
}

fn pledge_html(node: &Node, ctx: &RenderContext) -> String {
    let raw_amounts = document::setting(node, "items");
    let amounts: Vec<u32> = if raw_amounts.trim().is_empty() {
        vec![25, 50, 100, 250]
    } else {
        raw_amounts
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|s| s.trim().trim_start_matches('$').parse::<u32>().ok())
            .filter(|v| *v > 0 && *v <= 1_000_000)
            .take(8)
            .collect()
    };
    let amounts = if amounts.is_empty() {
        vec![25, 50, 100, 250]
    } else {
        amounts
    };
    let default_amount = amounts.get(1).copied().unwrap_or(amounts[0]);
    let target_post_id = document::setting(node, "target_post_id")
        .trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .unwrap_or(ctx.post_id);
    let payment_mode = if document::setting(node, "payment_mode") == "stripe" {
        "stripe"
    } else {
        "pledge"
    };
    let btn_prefix = document::setting(node, "label").trim();
    let btn_prefix = if btn_prefix.is_empty() {
        "Fund"
    } else {
        btn_prefix
    };
    let success_msg = document::setting(node, "body").trim();
    let success_attr = if success_msg.is_empty() {
        String::new()
    } else {
        format!(" data-success-msg=\"{}\"", escape(success_msg))
    };
    let id = safe_id(&node.id);
    let mut chips = String::from("<div class=\"ve-pledge-presets\" role=\"group\" aria-label=\"Preset pledge amounts\">");
    for amt in &amounts {
        let active = if *amt == default_amount { " is-active" } else { "" };
        let pressed = if *amt == default_amount { "true" } else { "false" };
        chips.push_str(&format!(
            "<button type=\"button\" class=\"ve-pledge-chip{active}\" data-pledge-preset=\"{amt}\" aria-pressed=\"{pressed}\">${amt}</button>"
        ));
    }
    chips.push_str("</div>");
    format!(
        "<form class=\"ve-form ve-form-grid ve-pledge-form\" method=\"post\" action=\"/visual/pledge\" data-ve-pledge data-btn-prefix=\"{}\"{success_attr}>\
         <input type=\"hidden\" name=\"post_id\" value=\"{target_post_id}\">\
         <input type=\"hidden\" name=\"element_id\" value=\"{}\">\
         <input type=\"hidden\" name=\"payment_mode\" value=\"{payment_mode}\">\
         <div class=\"ve-form-field ve-form-span-full\"><label for=\"ve-pl-amt-{id}\">Select or enter amount (USD)</label>{chips}\
         <input id=\"ve-pl-amt-{id}\" name=\"amount\" type=\"number\" inputmode=\"numeric\" min=\"1\" max=\"1000000\" step=\"1\" value=\"{default_amount}\" required></div>\
         <div class=\"ve-form-field\"><label for=\"ve-pl-name-{id}\">Full Name</label><input id=\"ve-pl-name-{id}\" name=\"donor_name\" type=\"text\" autocomplete=\"name\" placeholder=\"Alex Gurung\" required></div>\
         <div class=\"ve-form-field\"><label for=\"ve-pl-email-{id}\">Email</label><input id=\"ve-pl-email-{id}\" name=\"donor_email\" type=\"email\" autocomplete=\"email\" placeholder=\"alex@example.com\" required></div>\
         <div class=\"ve-form-field ve-form-span-full\"><label for=\"ve-pl-note-{id}\">Message (optional)</label><input id=\"ve-pl-note-{id}\" name=\"note\" type=\"text\" placeholder=\"Keep building great things!\"></div>\
         <div class=\"ve-form-actions ve-form-span-full\"><button type=\"submit\" class=\"ve-form-submit\" data-pledge-submit>{} ${default_amount} Now</button></div>\
         <p class=\"ve-form-status ve-form-span-full\" role=\"status\" aria-live=\"polite\" hidden></p></form>",
        escape(btn_prefix),
        escape(&node.id),
        escape(btn_prefix),
    )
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
    if value.starts_with('#') {
        return value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '#' | '-' | '_'))
            .take(80)
            .collect();
    }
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

fn safe_color_or(raw: &str, fallback: &str) -> String {
    let v = raw.trim();
    if !v.is_empty() && style::allowed_value("color", v) {
        v.to_string()
    } else {
        fallback.to_string()
    }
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
