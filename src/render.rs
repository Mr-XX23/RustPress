pub fn markdown_to_html(markdown: &str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(markdown));
    ammonia::clean(&html)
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
    fn keeps_uploaded_image_markup() {
        let html = markdown_to_html("![Dot](/uploads/2026/12/abcd.png)");
        assert!(html.contains("<img"));
        assert!(html.contains("/uploads/2026/12/abcd.png"));
        assert!(html.contains("Dot"));
    }
}
