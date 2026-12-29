pub fn markdown_to_html(markdown: &str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(markdown));
    ammonia::clean(&html)
}

pub fn clean_html(html: &str) -> String {
    ammonia::clean(html)
}

pub fn clean_editor_html(html: &str) -> String {
    use std::collections::{HashMap, HashSet};

    let mut builder = ammonia::Builder::default();
    builder
        .tags(HashSet::from([
            "section", "div", "p", "label", "textarea", "h2", "span",
        ]))
        .generic_attributes(HashSet::from(["class", "id", "lang", "title"]))
        .tag_attributes(HashMap::from([
            ("label", HashSet::from(["for"])),
            ("textarea", HashSet::from(["name", "rows"])),
            ("section", HashSet::from(["aria-labelledby"])),
        ]));
    builder.clean(html).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_script_tags() {
        let html = markdown_to_html("Hello\n\n<script>alert(1)</script>");
        assert!(html.contains("Hello"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn editor_html_keeps_textarea_and_drops_script() {
        let html = clean_editor_html(
            "<section><label for=\"body_markdown\">Body</label><textarea id=\"body_markdown\" name=\"body_markdown\" rows=\"4\">Hi</textarea><script>alert(1)</script></section>",
        );
        assert!(html.contains("textarea"));
        assert!(html.contains("name=\"body_markdown\""));
        assert!(!html.contains("script"));
    }

    #[test]
    fn keeps_uploaded_image_markup() {
        let html = markdown_to_html("![Dot](/uploads/2026/12/abcd.png)");
        assert!(html.contains("<img"));
        assert!(html.contains("/uploads/2026/12/abcd.png"));
        assert!(html.contains("Dot"));
    }
}
