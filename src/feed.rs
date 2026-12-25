use time::OffsetDateTime;
use time::format_description::well_known::{Rfc2822, Rfc3339};

use crate::content::FeedPost;

pub fn rss(
    site_title: &str,
    site_tagline: &str,
    public_url: &str,
    channel_path: &str,
    posts: &[FeedPost],
) -> String {
    let channel_link = absolute(public_url, channel_path);
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<rss version=\"2.0\">\n<channel>\n");
    push_tag(&mut xml, "title", site_title);
    push_tag(&mut xml, "link", &channel_link);
    push_tag(&mut xml, "description", site_tagline);
    for post in posts {
        let link = absolute(public_url, &post.path);
        xml.push_str("<item>\n");
        push_tag(&mut xml, "title", &post.title);
        push_tag(&mut xml, "link", &link);
        push_tag(&mut xml, "guid", &link);
        if let Some(date) = rfc822(&post.published_at) {
            push_tag(&mut xml, "pubDate", &date);
        }
        push_tag(&mut xml, "description", &post.excerpt);
        xml.push_str("</item>\n");
    }
    xml.push_str("</channel>\n</rss>\n");
    xml
}

fn absolute(public_url: &str, path: &str) -> String {
    format!("{}{path}", public_url.trim_end_matches('/'))
}

fn push_tag(xml: &mut String, name: &str, value: &str) {
    xml.push('<');
    xml.push_str(name);
    xml.push('>');
    xml.push_str(&escape(value));
    xml.push_str("</");
    xml.push_str(name);
    xml.push_str(">\n");
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn rfc822(iso: &str) -> Option<String> {
    OffsetDateTime::parse(iso, &Rfc3339)
        .ok()?
        .format(&Rfc2822)
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_feed_text() {
        let xml = rss(
            "A & B",
            "Notes",
            "http://127.0.0.1:8080",
            "/",
            &[FeedPost {
                title: "<Hi>".into(),
                slug: "hi".into(),
                excerpt: "Tom & Jerry".into(),
                published_at: "2026-12-24T00:00:00Z".into(),
                path: "/hi".into(),
            }],
        );
        assert!(xml.contains("<title>A &amp; B</title>"));
        assert!(xml.contains("<title>&lt;Hi&gt;</title>"));
        assert!(xml.contains("Tom &amp; Jerry"));
        assert!(xml.contains("http://127.0.0.1:8080/hi"));
        assert!(!xml.contains("<Hi>"));
    }
}
