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
    ("price-table", "Price table"),
    ("price-list", "Price list"),
    ("flip-box", "Flip box"),
    ("cta", "Call to action"),
    ("media-carousel", "Media carousel"),
    ("testimonial-carousel", "Testimonial carousel"),
    ("countdown", "Countdown"),
    ("share", "Share buttons"),
    ("blockquote", "Blockquote"),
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

pub fn known(name: &str) -> bool {
    WIDGETS.iter().any(|(id, _)| *id == name)
}

pub fn catalog_json() -> String {
    let items: Vec<serde_json::Value> = WIDGETS
        .iter()
        .map(|(id, label)| serde_json::json!({ "id": id, "label": label }))
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}
