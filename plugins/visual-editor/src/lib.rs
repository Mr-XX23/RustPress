mod document;
mod render;
mod style;
mod widgets;

pub use document::{Document, MAX_DOCUMENT_BYTES, Node, empty, parse};
pub use render::{LinkItem, PostCard, RenderContext, Rendered, escape, render};
pub use widgets::{WIDGETS, catalog_json};

pub const PLUGIN_ID: &str = "visual-editor";
pub const EDITOR_CSS: &str = include_str!("../assets/editor.css");
pub const EDITOR_JS: &str = include_str!("../assets/editor.js");
pub const PUBLIC_CSS: &str = include_str!("../assets/public.css");
pub const PUBLIC_JS: &str = include_str!("../assets/public.js");

pub fn starter_templates() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "Hero",
            "page",
            r#"{"version":1,"elements":[{"id":"hero","kind":"section","children":[{"id":"herocol","kind":"column","settings":{"width":"100"},"children":[{"id":"heroh","kind":"widget","widget":"heading","settings":{"text":"Build the page visually","tag":"h1"}},{"id":"herot","kind":"widget","widget":"text","settings":{"text":"Drag widgets onto the canvas, then publish."}},{"id":"herob","kind":"widget","widget":"button","settings":{"text":"Get started","href":"/"}}]}]}]}"#,
        ),
        (
            "Features",
            "section",
            r#"{"version":1,"elements":[{"id":"feat","kind":"section","children":[{"id":"f1","kind":"column","settings":{"width":"33"},"children":[{"id":"f1b","kind":"widget","widget":"icon-box","settings":{"text":"Layout","body":"Sections and columns.","icon":"check"}}]},{"id":"f2","kind":"column","settings":{"width":"33"},"children":[{"id":"f2b","kind":"widget","widget":"icon-box","settings":{"text":"Widgets","body":"Content blocks for a full page.","icon":"star"}}]},{"id":"f3","kind":"column","settings":{"width":"33"},"children":[{"id":"f3b","kind":"widget","widget":"icon-box","settings":{"text":"Responsive","body":"Desktop, tablet, and mobile.","icon":"heart"}}]}]}]}"#,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_heading_and_drops_script() {
        let document = parse(
            r#"{"version":1,"elements":[{"id":"s1","kind":"section","children":[{"id":"c1","kind":"column","settings":{"width":"100"},"children":[{"id":"h1","kind":"widget","widget":"heading","settings":{"text":"<script>alert(1)</script>Hello","tag":"h2"}},{"id":"x1","kind":"widget","widget":"html","settings":{"html":"<p>Safe</p><script>alert(1)</script>"}}]}]}]}"#,
        )
        .unwrap();
        let rendered = render(&document, &RenderContext::default());
        assert!(rendered.html.contains("Hello"));
        assert!(!rendered.html.contains("<script>"));
        assert!(rendered.html.contains("Safe"));
    }

    #[test]
    fn rejects_unknown_widget() {
        let err =
            parse(r#"{"version":1,"elements":[{"id":"w1","kind":"widget","widget":"nope"}]}"#)
                .unwrap_err();
        assert!(err.contains("Unknown"));
    }
}
