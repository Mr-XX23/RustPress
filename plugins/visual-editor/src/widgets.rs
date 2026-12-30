pub const WIDGETS: &[(&str, &str)] = &[
    ("heading", "Heading"),
    ("text", "Text editor"),
    ("image", "Image"),
    ("video", "Video"),
    ("button", "Button"),
    ("divider", "Divider"),
    ("spacer", "Spacer"),
    ("maps", "Google Maps"),
    ("icon", "Icon"),
    ("badge", "Badge"),
    ("card", "Card"),
    ("sparkline", "Sparkline Chart"),
    ("timeline", "Activity Timeline"),
    ("avatar", "Avatar Row"),
    ("filter-chips", "Filter Chips"),
    ("image-box", "Image box"),
    ("icon-box", "Icon box"),
    ("icon-list", "Icon list"),
    ("gallery", "Gallery"),
    ("carousel", "Image carousel"),
    ("counter", "Counter"),
    ("progress", "Progress bar"),
    ("testimonial", "Testimonial"),
    ("tabs", "Tabs"),
    ("accordion", "Accordion"),
    ("toggle", "Toggle"),
    ("social", "Social icons"),
    ("alert", "Alert"),
    ("audio", "Audio"),
    ("html", "HTML"),
    ("anchor", "Menu anchor"),
    ("rating", "Star rating"),
    ("read-more", "Read more"),
    ("posts", "Posts"),
    ("portfolio", "Portfolio"),
    ("slides", "Slides"),
    ("form", "Form"),
    ("pledge", "Pledge / Donate"),
    ("price-table", "Price table"),
    ("price-list", "Price list"),
    ("flip-box", "Flip box"),
    ("cta", "Call to action"),
    ("media-carousel", "Media carousel"),
    ("testimonial-carousel", "Testimonial carousel"),
    ("countdown", "Countdown"),
    ("share", "Share buttons"),
    ("blockquote", "Blockquote"),
    // Mobile App UI kit widgets (work on Web AND export cleanly to React Native)
    ("app-bar", "App Bar"),
    ("bottom-nav", "Bottom Tab Bar"),
    ("input", "Text Input"),
    ("switch", "Toggle Switch"),
    // Dynamic CMS widgets
    ("nav-menu", "Navigation menu"),
    ("search", "Search"),
    ("categories", "Categories"),
    ("pages", "Pages"),
    ("tag-cloud", "Tag cloud"),
    ("archives", "Archives"),
    ("rss", "RSS"),
    ("sidebar", "Sidebar"),
    ("site-title", "Site title"),
    ("site-logo", "Site logo"),
    ("page-title", "Page title"),
    ("post-title", "Post title"),
    ("post-content", "Post content"),
    ("post-excerpt", "Post excerpt"),
    ("featured-image", "Featured image"),
    ("author-box", "Author box"),
    ("post-nav", "Post navigation"),
    ("post-comments", "Post comments"),
];

pub fn category_of(id: &str) -> &'static str {
    match id {
        "heading" | "text" | "button" | "image" | "video" | "icon" | "badge" | "divider"
        | "spacer" | "html" => "basic",
        "app-bar" | "bottom-nav" | "card" | "input" | "switch" => "mobile",
        "sparkline" | "timeline" | "avatar" | "filter-chips" => "pro",
        "nav-menu" | "search" | "categories" | "pages" | "tag-cloud" | "archives" | "rss"
        | "sidebar" | "site-title" | "site-logo" | "page-title" | "post-title" | "post-content"
        | "post-excerpt" | "featured-image" | "author-box" | "post-nav" | "post-comments"
        | "posts" | "portfolio" => "cms",
        _ => "pro",
    }
}

pub fn known(name: &str) -> bool {
    WIDGETS.iter().any(|(id, _)| *id == name)
}

pub fn catalog_json() -> String {
    let items: Vec<serde_json::Value> = WIDGETS
        .iter()
        .map(|(id, label)| {
            serde_json::json!({
                "id": id,
                "label": label,
                "category": category_of(id),
            })
        })
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}
