use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::motion::MotionConfig;

pub const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;
pub const MAX_ELEMENTS: usize = 800;
pub const MAX_DEPTH: usize = 12;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Document {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub layout: String,
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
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
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub widget: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub states: StateStyles,
    #[serde(default)]
    pub motion: MotionConfig,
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StateStyles {
    #[serde(default)]
    pub hover: BTreeMap<String, String>,
    #[serde(default)]
    pub focus: BTreeMap<String, String>,
    #[serde(default)]
    pub active: BTreeMap<String, String>,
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
    if document.version != 1 && document.version != 2 {
        return Err("Unsupported visual document version.".into());
    }
    document.mode = match document.mode.as_str() {
        "mobile" => "mobile".into(),
        _ => "web".into(),
    };
    document.layout = match document.layout.as_str() {
        "canvas" => "canvas".into(),
        "full-width" => "full-width".into(),
        _ => "theme".into(),
    };
    sanitize_tokens(&mut document.tokens);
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
        mode: "web".into(),
        layout: "theme".into(),
        tokens: default_tokens(),
        settings: BTreeMap::new(),
        elements: vec![Node {
            id: "section1".into(),
            name: "Hero Section".into(),
            kind: "section".into(),
            style: Style {
                desktop: BTreeMap::from([
                    ("padding".into(), "48px 24px".into()),
                    ("gap".into(), "20px".into()),
                ]),
                ..Style::default()
            },
            children: vec![Node {
                id: "column1".into(),
                name: "Main Column".into(),
                kind: "column".into(),
                settings: BTreeMap::from([("width".into(), "100".into())]),
                ..Node::default()
            }],
            ..Node::default()
        }],
    }
}

pub fn default_tokens() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("primary".into(), "#3b6cf4".into()),
        ("secondary".into(), "#6366f1".into()),
        ("surface".into(), "#ffffff".into()),
        ("ink".into(), "#0f172a".into()),
        ("muted".into(), "#64748b".into()),
        ("radius".into(), "14px".into()),
    ])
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
    node.name = node.name.chars().take(60).collect();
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
    sanitize_style(&mut node.states.hover);
    sanitize_style(&mut node.states.focus);
    sanitize_style(&mut node.states.active);
    node.motion.sanitize();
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

fn sanitize_tokens(tokens: &mut BTreeMap<String, String>) {
    tokens.retain(|key, value| {
        matches!(
            key.as_str(),
            "primary" | "secondary" | "surface" | "ink" | "muted" | "radius" | "font_sans"
        ) && value.len() <= 120
            && !value
                .chars()
                .any(|c| matches!(c, '{' | '}' | ';' | '<' | '>' | '@'))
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
