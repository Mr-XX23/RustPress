use std::collections::BTreeMap;

const KEYS: &[&str] = &[
    // Layout & Flex / Grid
    "display",
    "flex_direction",
    "justify_content",
    "align_items",
    "align_self",
    "flex_wrap",
    "flex_grow",
    "flex_shrink",
    "flex_basis",
    "grid_template_columns",
    "grid_column",
    "gap",
    "row_gap",
    "column_gap",
    "width",
    "min_width",
    "max_width",
    "height",
    "min_height",
    "max_height",
    "aspect_ratio",
    "overflow",
    "overflow_x",
    "overflow_y",
    // Spacing
    "margin",
    "margin_top",
    "margin_right",
    "margin_bottom",
    "margin_left",
    "padding",
    "padding_top",
    "padding_right",
    "padding_bottom",
    "padding_left",
    // Typography
    "font_family",
    "font_size",
    "font_weight",
    "line_height",
    "letter_spacing",
    "text_align",
    "text_transform",
    "text_decoration",
    "white_space",
    "color",
    // Background & Surface
    "background",
    "background_gradient",
    "background_image",
    "background_size",
    "background_position",
    "opacity",
    // Borders & Shadows
    "border_width",
    "border_style",
    "border_color",
    "border_top",
    "border_right",
    "border_bottom",
    "border_left",
    "border_radius",
    "box_shadow",
    "text_shadow",
    // Position
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "z_index",
    // Effects & Transforms
    "filter_blur",
    "backdrop_blur",
    "transform_scale",
    "transform_rotate",
    "transform_translate_x",
    "transform_translate_y",
    "cursor",
    "transition",
    // Visibility, Legacy Motion & Custom CSS
    "hide",
    "motion",
    "custom_css",
];

pub fn allowed_key(key: &str) -> bool {
    KEYS.contains(&key)
}

pub fn allowed_value(key: &str, value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return true;
    }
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
        "background_gradient" => safe_gradient(value),
        "background_image" => safe_bg_image(value),
        "background_size" => matches!(value, "cover" | "contain" | "auto"),
        "background_position" => matches!(
            value,
            "center" | "top" | "bottom" | "left" | "right" | "top center" | "bottom center"
        ),
        "display" => matches!(
            value,
            "block" | "flex" | "inline-flex" | "grid" | "inline-block" | "none"
        ),
        "flex_direction" => matches!(value, "row" | "row-reverse" | "column" | "column-reverse"),
        "justify_content" => matches!(
            value,
            "start"
                | "end"
                | "flex-start"
                | "center"
                | "flex-end"
                | "space-between"
                | "space-around"
                | "space-evenly"
        ),
        "align_items" | "align_self" => matches!(
            value,
            "stretch"
                | "start"
                | "end"
                | "flex-start"
                | "center"
                | "flex-end"
                | "baseline"
                | "auto"
        ),
        "flex_wrap" => matches!(value, "nowrap" | "wrap" | "wrap-reverse"),
        "flex_grow" | "flex_shrink" => value
            .parse::<f32>()
            .is_ok_and(|n| (0.0..=12.0).contains(&n)),
        "grid_template_columns" => safe_grid_template(value),
        "grid_column" => safe_grid_span(value),
        "overflow" | "overflow_x" | "overflow_y" => {
            matches!(value, "visible" | "hidden" | "clip" | "auto" | "scroll")
        }
        "aspect_ratio" => safe_aspect_ratio(value),
        "font_family" => safe_font_family(value),
        "font_weight" => matches!(
            value,
            "300" | "400" | "500" | "600" | "700" | "800" | "900" | "normal" | "bold"
        ),
        "text_align" => matches!(value, "left" | "center" | "right" | "justify"),
        "text_transform" => matches!(value, "none" | "uppercase" | "lowercase" | "capitalize"),
        "text_decoration" => matches!(value, "none" | "underline" | "line-through"),
        "white_space" => matches!(value, "normal" | "nowrap" | "pre-line"),
        "border_top" | "border_right" | "border_bottom" | "border_left" => safe_border_side(value),
        "line_height" => value.parse::<f32>().is_ok_and(|n| (0.8..=3.5).contains(&n)),
        "opacity" => value.parse::<f32>().is_ok_and(|n| (0.0..=1.0).contains(&n)),
        "border_style" => matches!(value, "none" | "solid" | "dashed" | "dotted"),
        "box_shadow" | "text_shadow" => safe_shadow(value),
        "position" => matches!(
            value,
            "static" | "relative" | "absolute" | "sticky" | "fixed"
        ),
        "z_index" => value
            .parse::<i32>()
            .is_ok_and(|n| (-10..=9999).contains(&n)),
        "transform_scale" => value.parse::<f32>().is_ok_and(|n| (0.1..=4.0).contains(&n)),
        "transform_rotate" => value
            .parse::<f32>()
            .is_ok_and(|n| (-360.0..=360.0).contains(&n)),
        "filter_blur" | "backdrop_blur" => value
            .parse::<f32>()
            .is_ok_and(|n| (0.0..=80.0).contains(&n)),
        "cursor" => matches!(
            value,
            "auto" | "default" | "pointer" | "grab" | "not-allowed"
        ),
        "transition" => safe_transition(value),
        "hide" => matches!(value, "yes" | "no"),
        "motion" => crate::motion::known_preset(value),
        "custom_css" => safe_declarations(value),
        _ => length_list(value),
    }
}

pub fn token_css(tokens: &BTreeMap<String, String>) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    let mut out = String::from(".ve-doc{");
    for (k, v) in tokens {
        if v.trim().is_empty() {
            continue;
        }
        let css_key = k.replace('_', "-");
        out.push_str(&format!("--rusto-{css_key}:{};", v.trim()));
    }
    out.push('}');
    out
}

pub fn declarations(style: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let has_border_style = style
        .get("border_style")
        .is_some_and(|v| !v.trim().is_empty());
    let mut transforms: Vec<String> = Vec::new();

    for (key, raw) in style {
        let value = raw.trim();
        if value.is_empty() || matches!(key.as_str(), "hide" | "motion" | "custom_css") {
            continue;
        }
        match key.as_str() {
            "overflow_x" => {
                out.push_str(&format!("overflow-x:{value};"));
                if matches!(value, "auto" | "scroll") {
                    out.push_str("scrollbar-width:none;-webkit-overflow-scrolling:touch;");
                }
                continue;
            }
            "overflow_y" => {
                out.push_str(&format!("overflow-y:{value};"));
                continue;
            }
            "background_gradient" => {
                out.push_str(&format!("background-image:{value};"));
                continue;
            }
            "background_image" => {
                let safe = crate::render::safe_url(value);
                if !safe.is_empty() {
                    out.push_str(&format!("background-image:url(\"{safe}\");"));
                }
                continue;
            }
            "filter_blur" => {
                out.push_str(&format!("filter:blur({value}px);"));
                continue;
            }
            "backdrop_blur" => {
                out.push_str(&format!(
                    "backdrop-filter:blur({value}px);-webkit-backdrop-filter:blur({value}px);"
                ));
                continue;
            }
            "transform_translate_x" => {
                transforms.push(format!("translateX({value})"));
                continue;
            }
            "transform_translate_y" => {
                transforms.push(format!("translateY({value})"));
                continue;
            }
            "transform_scale" => {
                transforms.push(format!("scale({value})"));
                continue;
            }
            "transform_rotate" => {
                transforms.push(format!("rotate({value}deg)"));
                continue;
            }
            _ => {}
        }
        let prop = match key.as_str() {
            "flex_direction" => "flex-direction",
            "justify_content" => "justify-content",
            "align_items" => "align-items",
            "align_self" => "align-self",
            "flex_wrap" => "flex-wrap",
            "flex_grow" => "flex-grow",
            "flex_shrink" => "flex-shrink",
            "flex_basis" => "flex-basis",
            "grid_template_columns" => "grid-template-columns",
            "grid_column" => "grid-column",
            "row_gap" => "row-gap",
            "column_gap" => "column-gap",
            "min_width" => "min-width",
            "max_width" => "max-width",
            "min_height" => "min-height",
            "max_height" => "max-height",
            "aspect_ratio" => "aspect-ratio",
            "margin_top" => "margin-top",
            "margin_right" => "margin-right",
            "margin_bottom" => "margin-bottom",
            "margin_left" => "margin-left",
            "padding_top" => "padding-top",
            "padding_right" => "padding-right",
            "padding_bottom" => "padding-bottom",
            "padding_left" => "padding-left",
            "font_family" => {
                let stack = match value {
                    "mono" => "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                    "serif" => "Georgia, Cambria, serif",
                    "sans" => "\"Plus Jakarta Sans\", Inter, system-ui, sans-serif",
                    other => other,
                };
                out.push_str(&format!("font-family:{stack};"));
                continue;
            }
            "font_size" => "font-size",
            "font_weight" => "font-weight",
            "line_height" => "line-height",
            "letter_spacing" => "letter-spacing",
            "text_align" => "text-align",
            "text_transform" => "text-transform",
            "text_decoration" => "text-decoration",
            "white_space" => "white-space",
            "background_size" => "background-size",
            "background_position" => "background-position",
            "border_radius" => "border-radius",
            "border_width" => "border-width",
            "border_style" => "border-style",
            "border_color" => "border-color",
            "border_top" => "border-top",
            "border_right" => "border-right",
            "border_bottom" => "border-bottom",
            "border_left" => "border-left",
            "box_shadow" => "box-shadow",
            "text_shadow" => "text-shadow",
            "z_index" => "z-index",
            other => other,
        };
        if (key == "border_width" || key == "border_color") && !has_border_style {
            out.push_str("border-style:solid;");
        }
        out.push_str(prop);
        out.push(':');
        out.push_str(value);
        out.push(';');
    }
    if !transforms.is_empty() {
        out.push_str(&format!("transform:{};", transforms.join(" ")));
    }
    if let Some(extra) = style.get("custom_css")
        && safe_declarations(extra)
    {
        let trimmed = extra.trim();
        if !trimmed.is_empty() {
            out.push_str(trimmed);
            if !trimmed.ends_with(';') {
                out.push(';');
            }
        }
    }
    out
}

fn color_or_empty(value: &str) -> bool {
    if value.is_empty() || value == "transparent" || value == "currentColor" {
        return true;
    }
    if let Some(var) = value
        .strip_prefix("var(--rusto-")
        .and_then(|s| s.strip_suffix(')'))
    {
        return !var.is_empty() && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    }
    if let Some(hex) = value.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let lower = value.to_ascii_lowercase();
    if (lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla("))
        && value.ends_with(')')
    {
        return value.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '(' | ')' | ',' | '.' | '%' | '/' | ' ')
        });
    }
    false
}

fn safe_gradient(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if !(lower.starts_with("linear-gradient(") || lower.starts_with("radial-gradient("))
        || !value.ends_with(')')
    {
        return false;
    }
    if lower.contains("url(") || lower.contains("expression") || lower.contains("javascript") {
        return false;
    }
    value.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '(' | ')' | ',' | '.' | '%' | '#' | '-' | '/' | ' ')
    })
}

fn safe_bg_image(value: &str) -> bool {
    !crate::render::safe_url(value).is_empty()
}

fn safe_grid_template(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains("url(") || lower.contains("expression") {
        return false;
    }
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '(' | ')' | ',' | '.' | '%' | '-' | ' '))
}

fn safe_grid_span(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '/' | '-'))
}

fn safe_aspect_ratio(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '/' | '.' | ' '))
}

fn safe_border_side(value: &str) -> bool {
    if value == "none" {
        return true;
    }
    value.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, ' ' | '#' | '(' | ')' | ',' | '.' | '%' | '/' | '-')
    })
}

fn safe_font_family(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | ',' | '-' | '\'' | '"'))
}

fn safe_shadow(value: &str) -> bool {
    if value == "none" {
        return true;
    }
    let lower = value.to_ascii_lowercase();
    if lower.contains("url(") || lower.contains("expression") {
        return false;
    }
    value.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, ' ' | ',' | '.' | '-' | '#' | '(' | ')' | '%' | '/')
    })
}

fn safe_transition(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | ',' | '.' | '-' | '(' | ')'))
}

fn length_list(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    value.split_whitespace().all(length_token)
}

fn length_token(token: &str) -> bool {
    if matches!(
        token,
        "0" | "auto" | "fit-content" | "max-content" | "min-content" | "none"
    ) {
        return true;
    }
    let number = token
        .trim_end_matches("px")
        .trim_end_matches("rem")
        .trim_end_matches("em")
        .trim_end_matches("vw")
        .trim_end_matches("vh")
        .trim_end_matches("dvh")
        .trim_end_matches("dvw")
        .trim_end_matches('%');
    number != token && number.parse::<f32>().is_ok_and(|n| n.abs() <= 4000.0)
}

/// Splits widget style properties into (outer_wrapper_map, inner_element_map)
/// so buttons, badges, icons, and inputs receive surface/text/border styling directly
/// without creating double boxes on the outer `.ve-widget` wrapper.
pub fn split_widget_style(
    widget: &str,
    map: &BTreeMap<String, String>,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut outer = BTreeMap::new();
    let mut inner = BTreeMap::new();
    let targets_inner = matches!(widget, "button" | "badge" | "icon" | "bottom-nav" | "input");
    for (k, v) in map {
        let is_outer_for_input = widget == "input" && matches!(k.as_str(), "width" | "max_width");
        if targets_inner
            && !is_outer_for_input
            && matches!(
                k.as_str(),
                "background"
                    | "background_gradient"
                    | "color"
                    | "padding"
                    | "padding_top"
                    | "padding_right"
                    | "padding_bottom"
                    | "padding_left"
                    | "border_width"
                    | "border_style"
                    | "border_color"
                    | "border_top"
                    | "border_right"
                    | "border_bottom"
                    | "border_left"
                    | "border_radius"
                    | "box_shadow"
                    | "font_size"
                    | "font_weight"
                    | "font_family"
                    | "line_height"
                    | "letter_spacing"
                    | "white_space"
                    | "width"
                    | "height"
                    | "min_height"
            )
        {
            inner.insert(k.clone(), v.clone());
        } else {
            outer.insert(k.clone(), v.clone());
        }
    }
    (outer, inner)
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
