use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MAX_DOCUMENT_BYTES: usize = 512 * 1024;
pub const MAX_ELEMENTS: usize = 400;
pub const MAX_DEPTH: usize = 8;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Document {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub elements: Vec<Node>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Node {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub widget: String,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Style {
    #[serde(default)]
    pub desktop: BTreeMap<String, String>,
    #[serde(default)]
    pub tablet: BTreeMap<String, String>,
    #[serde(default)]
    pub mobile: BTreeMap<String, String>,
}

pub fn parse(raw: &str) -> Result<Document, String> {
    if raw.len() > MAX_DOCUMENT_BYTES {
        return Err("That visual document is too large.".into());
    }
    let mut document: Document = serde_json::from_str(raw)
        .map_err(|_| "The visual document is not valid JSON.".to_string())?;
    if document.version == 0 {
        document.version = 1;
    }
    if document.version != 1 {
        return Err("Unsupported visual document version.".into());
    }
    let mut count = 0;
    for node in &mut document.elements {
        validate_node(node, 1, &mut count)?;
    }
    sanitize_settings(&mut document.settings);
    Ok(document)
}

pub fn empty() -> Document {
    Document {
        version: 1,
        settings: BTreeMap::new(),
        elements: vec![Node {
            id: "section1".into(),
            kind: "section".into(),
            children: vec![Node {
                id: "column1".into(),
                kind: "column".into(),
                settings: BTreeMap::from([("width".into(), "100".into())]),
                ..Node::default()
            }],
            ..Node::default()
        }],
    }
}

fn validate_node(node: &mut Node, depth: usize, count: &mut usize) -> Result<(), String> {
    *count += 1;
    if *count > MAX_ELEMENTS {
        return Err("That visual document has too many elements.".into());
    }
    if depth > MAX_DEPTH {
        return Err("That visual document is nested too deeply.".into());
    }
    node.id = clean_id(&node.id);
    if node.id.is_empty() {
        return Err("Every visual element needs an id.".into());
    }
    match node.kind.as_str() {
        "section" | "container" | "column" | "widget" => {}
        _ => return Err("Unknown visual element.".into()),
    }
    if node.kind == "widget" && !crate::widgets::known(&node.widget) {
        return Err("Unknown visual widget.".into());
    }
    sanitize_settings(&mut node.settings);
    sanitize_style(&mut node.style.desktop);
    sanitize_style(&mut node.style.tablet);
    sanitize_style(&mut node.style.mobile);
    for child in &mut node.children {
        validate_node(child, depth + 1, count)?;
    }
    Ok(())
}

fn clean_id(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(40)
        .collect()
}

fn sanitize_settings(settings: &mut BTreeMap<String, String>) {
    settings.retain(|key, value| {
        key.len() <= 40
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && value.len() <= 20_000
    });
}

fn sanitize_style(style: &mut BTreeMap<String, String>) {
    style.retain(|key, value| {
        crate::style::allowed_key(key) && crate::style::allowed_value(key, value)
    });
}

pub fn setting<'a>(node: &'a Node, key: &str) -> &'a str {
    node.settings.get(key).map(String::as_str).unwrap_or("")
}
