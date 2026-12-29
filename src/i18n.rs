#[derive(Clone, Debug, serde::Serialize)]
pub struct Chrome {
    pub lang: String,
    pub search: String,
    pub rss: String,
    pub published_with: String,
    pub widget: String,
    pub noindex: bool,
    pub footer_menu: Vec<crate::menus::NavItem>,
}

pub fn chrome(locale: &str, widget: String) -> Chrome {
    let spanish = locale == "es";
    Chrome {
        lang: if spanish { "es".into() } else { "en".into() },
        search: if spanish {
            "Buscar".into()
        } else {
            "Search".into()
        },
        rss: "RSS".into(),
        published_with: if spanish {
            "Publicado con RustPress.".into()
        } else {
            "Published with RustPress.".into()
        },
        widget,
        noindex: false,
        footer_menu: Vec::new(),
    }
}

pub fn valid_locale(locale: &str) -> bool {
    matches!(locale, "en" | "es")
}
