use std::collections::BTreeMap;

const KEYS: &[&str] = &[
    "margin",
    "padding",
    "color",
    "background",
    "font_size",
    "font_weight",
    "text_align",
    "line_height",
    "border_radius",
    "border_width",
    "border_color",
    "width",
    "min_height",
    "gap",
    "hide",
    "motion",
    "custom_css",
];

pub fn allowed_key(key: &str) -> bool {
    KEYS.contains(&key)
}

pub fn allowed_value(key: &str, value: &str) -> bool {
    if value.len() > 500 {
        return false;
    }
    if value
        .chars()
        .any(|c| matches!(c, '{' | '}' | '<' | '>' | ';' | '@'))
        && key != "custom_css"
    {
        return false;
    }
    match key {
        "color" | "background" | "border_color" => color_or_empty(value),
        "font_weight" => matches!(
            value,
            "400" | "500" | "600" | "700" | "800" | "normal" | "bold"
        ),
        "text_align" => matches!(value, "left" | "center" | "right" | "justify"),
        "hide" => matches!(value, "yes" | "no" | ""),
        "motion" => matches!(value, "" | "fade" | "slide" | "zoom"),
        "custom_css" => safe_declarations(value),
        "line_height" => value.parse::<f32>().is_ok_and(|n| (0.8..=3.0).contains(&n)),
        _ => length_list(value),
    }
}

pub fn declarations(style: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (key, value) in style {
        if value.is_empty() || key == "hide" || key == "motion" || key == "custom_css" {
            continue;
        }
        let prop = match key.as_str() {
            "font_size" => "font-size",
            "font_weight" => "font-weight",
            "text_align" => "text-align",
            "line_height" => "line-height",
            "border_radius" => "border-radius",
            "border_width" => "border-width",
            "border_color" => "border-color",
            "min_height" => "min-height",
            other => other,
        };
        if key == "border_width" || key == "border_color" {
            out.push_str("border-style:solid;");
        }
        out.push_str(prop);
        out.push(':');
        out.push_str(value);
        out.push(';');
    }
    if let Some(extra) = style.get("custom_css")
        && safe_declarations(extra)
    {
        out.push_str(extra);
        if !extra.ends_with(';') {
            out.push(';');
        }
    }
    out
}

fn color_or_empty(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let hex = value.strip_prefix('#').unwrap_or("");
    (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn length_list(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    value.split_whitespace().all(length_token)
}

fn length_token(token: &str) -> bool {
    if token == "0" || token == "auto" {
        return true;
    }
    let number = token
        .trim_end_matches("px")
        .trim_end_matches("rem")
        .trim_end_matches("em")
        .trim_end_matches('%');
    number != token && number.parse::<f32>().is_ok_and(|n| n.abs() <= 2000.0)
}

fn safe_declarations(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains("expression")
        || lower.contains("javascript")
        || lower.contains("@import")
        || lower.contains("url(")
        || value.contains('<')
        || value.contains('}')
        || value.contains('{')
    {
        return false;
    }
    value.split(';').all(|part| {
        let part = part.trim();
        part.is_empty()
            || part.split_once(':').is_some_and(|(prop, val)| {
                !prop.is_empty()
                    && prop.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
                    && !val.trim().is_empty()
            })
    })
}
