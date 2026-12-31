mod document;
mod export;
mod icons;
mod motion;
mod render;
mod style;
mod widgets;

pub use document::{Document, MAX_DOCUMENT_BYTES, Node, StateStyles, Style, empty, parse};
pub use export::{export_html, export_react_native};
pub use icons::catalog_json as icon_catalog_json;
pub use motion::{CustomKeyframe, MotionConfig};
pub use render::{CollectionItem, LinkItem, PostCard, RenderContext, Rendered, escape, render};
pub use widgets::{WIDGETS, catalog_json};

pub const PLUGIN_ID: &str = "visual-editor";
pub const PLUGIN_NAME: &str = "Rusto Visual Builder";
pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EDITOR_CSS: &str = include_str!("../assets/editor.css");
pub const EDITOR_JS: &str = include_str!("../assets/editor.js");
pub const PUBLIC_CSS: &str = include_str!("../assets/public.css");
pub const PUBLIC_JS: &str = include_str!("../assets/public.js");

pub fn starter_templates() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "SaaS Hero",
            "page",
            r##"{"version":1,"mode":"web","tokens":{"primary":"#3b6cf4","secondary":"#6366f1","surface":"#ffffff","ink":"#0f172a","muted":"#64748b","radius":"14px"},"elements":[{"id":"hero","name":"Hero Section","kind":"section","style":{"desktop":{"padding":"72px 24px","background_gradient":"linear-gradient(135deg, #0f172a 0%, #1e293b 60%, #1d4ed8 100%)","border_radius":"20px","color":"#ffffff"}},"children":[{"id":"herocol","name":"Hero Column","kind":"column","settings":{"width":"100"},"style":{"desktop":{"align_items":"center","text_align":"center","gap":"18px"}},"children":[{"id":"herobadge","name":"Release Badge","kind":"widget","widget":"badge","settings":{"text":"Rusto Visual Studio"},"style":{"desktop":{"background":"rgba(91, 140, 255, 0.2)","color":"#93b4ff"}},"motion":{"preset":"fade-down","duration_ms":500}},{"id":"heroh","name":"Headline","kind":"widget","widget":"heading","settings":{"text":"Design web and mobile visually.","tag":"h1"},"style":{"desktop":{"font_size":"48px","font_weight":"800","line_height":"1.1","color":"#ffffff"},"mobile":{"font_size":"32px"}},"motion":{"preset":"fade-up","duration_ms":600,"delay_ms":100}},{"id":"herot","name":"Subheadline","kind":"widget","widget":"text","settings":{"text":"Full Flexbox and Grid control, scroll motion, live hover states, and clean React Native export."},"style":{"desktop":{"font_size":"18px","color":"#cbd5e1","max_width":"640px","margin":"0 auto"}},"motion":{"preset":"fade-up","duration_ms":600,"delay_ms":180}},{"id":"herob","name":"Primary CTA","kind":"widget","widget":"button","settings":{"text":"Get Started","href":"/"},"style":{"desktop":{"background":"#3b6cf4","color":"#ffffff","padding":"14px 28px","border_radius":"12px","font_weight":"700"}},"motion":{"preset":"zoom-in","duration_ms":500,"delay_ms":240,"hover_effect":"lift"}}]}]}]}"##,
        ),
        (
            "Bento Features",
            "section",
            r##"{"version":1,"mode":"web","elements":[{"id":"bento","name":"Bento Grid","kind":"container","style":{"desktop":{"display":"grid","grid_template_columns":"repeat(3, minmax(0, 1fr))","gap":"20px","padding":"24px 0"},"mobile":{"grid_template_columns":"1fr"}},"children":[{"id":"b1","name":"Feature 1","kind":"widget","widget":"card","settings":{"text":"Flexbox & Grid","body":"Nest containers with full responsive control per breakpoint."},"motion":{"preset":"fade-up","trigger":"scroll","duration_ms":550,"hover_effect":"lift"}},{"id":"b2","name":"Feature 2","kind":"widget","widget":"card","settings":{"text":"Motion Studio","body":"20+ entrance, scroll-reveal, parallax, and hover micro-interactions."},"motion":{"preset":"fade-up","trigger":"scroll","duration_ms":550,"delay_ms":100,"hover_effect":"lift"}},{"id":"b3","name":"Feature 3","kind":"widget","widget":"card","settings":{"text":"React Native Export","body":"Export mobile screens directly to TypeScript TSX + StyleSheet."},"motion":{"preset":"fade-up","trigger":"scroll","duration_ms":550,"delay_ms":200,"hover_effect":"lift"}}]}]}"##,
        ),
        (
            "Pricing Table",
            "section",
            r##"{"version":1,"mode":"web","elements":[{"id":"pricing","name":"Pricing Grid","kind":"container","style":{"desktop":{"display":"grid","grid_template_columns":"repeat(3, minmax(0, 1fr))","gap":"20px","padding":"32px 0"},"mobile":{"grid_template_columns":"1fr"}},"children":[{"id":"p1","name":"Starter Plan","kind":"widget","widget":"price-table","settings":{"text":"Starter","price":"$0","body":"1 site\nAll 64 widgets\nHTML export","label":"Start Free","href":"/register"},"motion":{"preset":"fade-up","trigger":"scroll","hover_effect":"lift"}},{"id":"p2","name":"Pro Plan","kind":"widget","widget":"price-table","settings":{"text":"Pro Studio","price":"$29/mo","body":"Unlimited pages\nMotion & Parallax\nReact Native TSX export","label":"Upgrade Pro","href":"/register"},"style":{"desktop":{"border_color":"#3b6cf4","border_width":"2px","box_shadow":"0 12px 32px rgba(59, 108, 244, 0.16)"}},"motion":{"preset":"fade-up","trigger":"scroll","delay_ms":100,"hover_effect":"glow"}},{"id":"p3","name":"Team Plan","kind":"widget","widget":"price-table","settings":{"text":"Enterprise","price":"$99/mo","body":"Custom tokens\nPostgres HA\nPriority support","label":"Contact Sales","href":"/"},"motion":{"preset":"fade-up","trigger":"scroll","delay_ms":200,"hover_effect":"lift"}}]}]}"##,
        ),
        (
            "Mobile App Shell",
            "page",
            r##"{"version":1,"mode":"mobile","tokens":{"primary":"#3b6cf4","secondary":"#6366f1","surface":"#f8fafd","ink":"#0f172a","muted":"#64748b","radius":"16px"},"elements":[{"id":"mbar","name":"Top App Bar","kind":"widget","widget":"app-bar","settings":{"text":"Rusto Wallet","label":"Settings","href":"/settings"}},{"id":"mwrap","name":"Screen Body","kind":"container","style":{"desktop":{"display":"flex","flex_direction":"column","gap":"16px","padding":"16px"}},"children":[{"id":"mhero","name":"Balance Card","kind":"widget","widget":"card","settings":{"text":"$12,480.00","body":"Available Balance · +14.2% this month","label":"Send Money","href":"/send"},"style":{"desktop":{"background_gradient":"linear-gradient(135deg, #2563eb 0%, #4f46e5 100%)","color":"#ffffff","border_radius":"18px","padding":"20px"}},"motion":{"preset":"fade-up","duration_ms":500}},{"id":"msearch","name":"Quick Search","kind":"widget","widget":"input","settings":{"text":"Search transactions","body":"Coffee, rent, invoice…"}},{"id":"mtoggle","name":"Notifications Toggle","kind":"widget","widget":"switch","settings":{"text":"Instant push alerts"}},{"id":"mcard2","name":"Recent Activity","kind":"widget","widget":"card","settings":{"text":"Design System Kit","body":"Completed · $49.00"}}]},{"id":"mtabs","name":"Bottom Tabs","kind":"widget","widget":"bottom-nav","settings":{"items":"Home|/\nCards|/cards\nActivity|/activity\nProfile|/profile"}}]}"##,
        ),
        (
            "Mobile Onboarding & Auth",
            "page",
            r##"{"version":1,"mode":"mobile","tokens":{"primary":"#3b6cf4","secondary":"#6366f1","surface":"#ffffff","ink":"#0f172a","muted":"#64748b","radius":"16px"},"elements":[{"id":"authwrap","name":"Auth Container","kind":"container","style":{"desktop":{"display":"flex","flex_direction":"column","gap":"16px","padding":"28px 20px"}},"children":[{"id":"abdg","name":"App Badge","kind":"widget","widget":"badge","settings":{"text":"Welcome Back"},"motion":{"preset":"fade-down","duration_ms":450}},{"id":"ah1","name":"Title","kind":"widget","widget":"heading","settings":{"text":"Sign in to your account","tag":"h1"},"style":{"desktop":{"font_size":"28px","font_weight":"800"}},"motion":{"preset":"fade-up","duration_ms":500}},{"id":"ap1","name":"Subtitle","kind":"widget","widget":"text","settings":{"text":"Sync your projects across web, iOS, and Android."},"style":{"desktop":{"color":"#64748b"}}},{"id":"ain1","name":"Email Input","kind":"widget","widget":"input","settings":{"text":"Email","body":"alex@studio.dev"}},{"id":"ain2","name":"Password Input","kind":"widget","widget":"input","settings":{"text":"Password","body":"••••••••"}},{"id":"asw","name":"Remember Toggle","kind":"widget","widget":"switch","settings":{"text":"Keep me signed in"}},{"id":"abtn","name":"Submit Button","kind":"widget","widget":"button","settings":{"text":"Continue","href":"/"},"style":{"desktop":{"width":"100%","border_radius":"12px","padding":"14px"}},"motion":{"preset":"zoom-in","delay_ms":150,"hover_effect":"press"}}]}]}"##,
        ),
        (
            "Mobile Shop Feed",
            "page",
            r##"{"version":1,"mode":"mobile","tokens":{"primary":"#3b6cf4","secondary":"#6366f1","surface":"#f8fafd","ink":"#0f172a","muted":"#64748b","radius":"16px"},"elements":[{"id":"sbar","name":"Shop Header","kind":"widget","widget":"app-bar","settings":{"text":"Rusto Store","label":"Cart (2)","href":"/cart"}},{"id":"sbody","name":"Store Feed","kind":"container","style":{"desktop":{"display":"flex","flex_direction":"column","gap":"14px","padding":"14px"}},"children":[{"id":"ssrch","name":"Search Products","kind":"widget","widget":"input","settings":{"text":"Search catalog","body":"Sneakers, headphones, watches…"}},{"id":"sgrid","name":"Product Grid","kind":"container","style":{"desktop":{"display":"grid","grid_template_columns":"repeat(2, minmax(0, 1fr))","gap":"12px"}},"children":[{"id":"sp1","name":"Product 1","kind":"widget","widget":"card","settings":{"text":"Air Pulse Pro","body":"$189 · Spatial Audio","label":"Add","href":"/cart"},"motion":{"preset":"fade-up","hover_effect":"lift"}},{"id":"sp2","name":"Product 2","kind":"widget","widget":"card","settings":{"text":"Studio Watch","body":"$249 · Titanium","label":"Add","href":"/cart"},"motion":{"preset":"fade-up","delay_ms":100,"hover_effect":"lift"}}]},{"id":"sprog","name":"Free Shipping Goal","kind":"widget","widget":"progress","settings":{"text":"Free Express Shipping","number":"80"}}]},{"id":"stabs","name":"Shop Tabs","kind":"widget","widget":"bottom-nav","settings":{"items":"Shop|/\nDeals|/deals\nCart|/cart\nAccount|/account"}}]}"##,
        ),
        (
            "Testimonials & FAQ",
            "section",
            r##"{"version":1,"mode":"web","elements":[{"id":"tfwrap","name":"Social Proof Section","kind":"container","style":{"desktop":{"display":"grid","grid_template_columns":"repeat(2, minmax(0, 1fr))","gap":"24px","padding":"32px 0"},"mobile":{"grid_template_columns":"1fr"}},"children":[{"id":"tfleft","name":"Testimonial Card","kind":"container","style":{"desktop":{"display":"flex","flex_direction":"column","gap":"12px","padding":"24px","border_radius":"16px","background":"#f8fafc","border_width":"1px","border_color":"#e2e8f0"}},"motion":{"preset":"fade-right","trigger":"scroll"},"children":[{"id":"tfrat","name":"5 Stars","kind":"widget","widget":"rating","settings":{"number":"5"}},{"id":"tftst","name":"Quote","kind":"widget","widget":"testimonial","settings":{"text":"Maya Chen · Design Lead","body":"We rebuilt our landing pages and mobile onboarding in Rusto in one afternoon."}}]},{"id":"tfright","name":"FAQ Accordion","kind":"widget","widget":"accordion","settings":{"items":"Does Rusto work with PostgreSQL?|Yes, all Rusto documents work identically on SQLite and PostgreSQL.\nCan I export to React Native?|Yes, click Export Code in Rusto Studio to copy or download TypeScript TSX.\nDoes Markdown stay safe?|Yes, Rusto stores visual layouts separately without overwriting Markdown."},"motion":{"preset":"fade-left","trigger":"scroll"}}]}]}"##,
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

    #[test]
    fn compiles_advanced_styles_states_motion_and_react_native() {
        let raw = r##"{
            "version": 1,
            "mode": "mobile",
            "tokens": { "primary": "#3b6cf4", "surface": "#ffffff" },
            "elements": [
                {
                    "id": "bar1",
                    "kind": "widget",
                    "widget": "app-bar",
                    "settings": { "text": "Rusto App", "label": "Pro" }
                },
                {
                    "id": "grid1",
                    "kind": "container",
                    "style": {
                        "desktop": {
                            "display": "grid",
                            "grid_template_columns": "repeat(2, minmax(0, 1fr))",
                            "gap": "16px",
                            "background_gradient": "linear-gradient(135deg, #3b6cf4 0%, #6366f1 100%)",
                            "backdrop_blur": "12",
                            "transform_scale": "1.02",
                            "padding": "20px"
                        },
                        "mobile": { "grid_template_columns": "1fr" }
                    },
                    "states": {
                        "hover": { "opacity": "0.95", "box_shadow": "0 12px 24px rgba(15, 23, 42, 0.2)" }
                    },
                    "motion": {
                        "preset": "fade-up",
                        "trigger": "scroll",
                        "duration_ms": 650,
                        "delay_ms": 120,
                        "easing": "spring",
                        "hover_effect": "lift"
                    },
                    "children": [
                        {
                            "id": "btn1",
                            "kind": "widget",
                            "widget": "button",
                            "settings": { "text": "Launch", "href": "https://example.com" }
                        }
                    ]
                },
                {
                    "id": "nav1",
                    "kind": "widget",
                    "widget": "bottom-nav",
                    "settings": { "items": "Home|/\nProfile|/profile" }
                }
            ]
        }"##;
        let doc = parse(raw).unwrap();
        let rendered = render(&doc, &RenderContext::default());
        assert!(rendered.css.contains("--rusto-primary:#3b6cf4"));
        assert!(rendered.css.contains("display:grid;"));
        assert!(rendered.css.contains("backdrop-filter:blur(12px);"));
        assert!(rendered.css.contains("transform:scale(1.02);"));
        assert!(rendered.css.contains(".ve-grid1:hover{"));
        assert!(rendered.css.contains("--ru-dur:650ms;--ru-delay:120ms;"));
        assert!(
            rendered
                .html
                .contains("ve-motion-fade-up ru-scroll-reveal ru-hover-lift")
        );
        assert!(rendered.html.contains("data-ru-scroll=\"1\""));
        assert!(rendered.html.contains("ve-app-bar"));
        assert!(rendered.html.contains("ve-bottom-nav"));

        let rn = export_react_native(&doc, "Home");
        assert!(rn.contains("export default function HomeScreen()"));
        assert!(rn.contains("function MotionBox("));
        assert!(rn.contains("StyleSheet.create({"));
        assert!(rn.contains("Rusto App"));
        assert!(rn.contains("Launch"));
        assert!(rn.contains("bottomNav"));

        let html_doc = export_html(&doc, &RenderContext::default(), "Rusto Export");
        assert!(html_doc.contains("<!DOCTYPE html>"));
        assert!(html_doc.contains("Rusto Export"));
        assert!(html_doc.contains("ve-motion-fade-up"));
    }

    #[test]
    fn compiles_custom_keyframes_and_token_rn_colors() {
        let raw = r##"{
            "version": 1,
            "mode": "web",
            "tokens": { "primary": "#3b6cf4" },
            "elements": [{
                "id": "hero1",
                "kind": "widget",
                "widget": "heading",
                "settings": { "text": "Keyframe Hero", "tag": "h1" },
                "style": { "desktop": { "color": "var(--rusto-primary)" } },
                "motion": {
                    "preset": "custom",
                    "duration_ms": 800,
                    "custom": {
                        "from_opacity": 0.0,
                        "to_opacity": 1.0,
                        "from_y": 36,
                        "to_y": 0,
                        "from_scale": 0.9,
                        "to_scale": 1.0,
                        "from_blur": 8,
                        "to_blur": 0
                    }
                }
            }]
        }"##;
        let doc = parse(raw).unwrap();
        let rendered = render(&doc, &RenderContext::default());
        assert!(rendered.css.contains("@keyframes ru-kf-hero1{"));
        assert!(rendered.css.contains("translate3d(0px,36px,0)"));
        assert!(rendered.css.contains("filter:blur(8px);"));

        let rn = export_react_native(&doc, "Custom");
        assert!(rn.contains("color: TOKENS.primary"));
    }
}
