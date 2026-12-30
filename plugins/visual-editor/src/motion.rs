use serde::{Deserialize, Serialize};

pub const PRESETS: &[&str] = &[
    "",
    "custom",
    "fade",
    "fade-up",
    "fade-down",
    "fade-left",
    "fade-right",
    "slide",
    "slide-up",
    "slide-down",
    "zoom",
    "zoom-in",
    "zoom-out",
    "flip-x",
    "flip-y",
    "bounce-in",
    "blur-in",
    "rotate-in",
    "float",
    "pulse",
    "spin-slow",
    "shimmer",
];

pub const HOVER_EFFECTS: &[&str] = &["", "lift", "grow", "glow", "tilt", "press", "shine"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CustomKeyframe {
    #[serde(default)]
    pub from_opacity: Option<f32>,
    #[serde(default)]
    pub to_opacity: Option<f32>,
    #[serde(default)]
    pub from_y: i16,
    #[serde(default)]
    pub to_y: i16,
    #[serde(default)]
    pub from_x: i16,
    #[serde(default)]
    pub to_x: i16,
    #[serde(default)]
    pub from_scale: Option<f32>,
    #[serde(default)]
    pub to_scale: Option<f32>,
    #[serde(default)]
    pub from_rotate: i16,
    #[serde(default)]
    pub to_rotate: i16,
    #[serde(default)]
    pub from_blur: u8,
    #[serde(default)]
    pub to_blur: u8,
}

impl CustomKeyframe {
    pub fn sanitize(&mut self) {
        if let Some(v) = &mut self.from_opacity {
            *v = v.clamp(0.0, 1.0);
        }
        if let Some(v) = &mut self.to_opacity {
            *v = v.clamp(0.0, 1.0);
        }
        self.from_x = self.from_x.clamp(-400, 400);
        self.to_x = self.to_x.clamp(-400, 400);
        self.from_y = self.from_y.clamp(-400, 400);
        self.to_y = self.to_y.clamp(-400, 400);
        if let Some(v) = &mut self.from_scale {
            *v = v.clamp(0.1, 3.0);
        }
        if let Some(v) = &mut self.to_scale {
            *v = v.clamp(0.1, 3.0);
        }
        self.from_rotate = self.from_rotate.clamp(-360, 360);
        self.to_rotate = self.to_rotate.clamp(-360, 360);
        self.from_blur = self.from_blur.min(40);
        self.to_blur = self.to_blur.min(40);
    }

    pub fn css_keyframes(&self, node_id: &str) -> String {
        let f_op = self.from_opacity.unwrap_or(0.0);
        let t_op = self.to_opacity.unwrap_or(1.0);
        let f_sc = self.from_scale.unwrap_or(1.0);
        let t_sc = self.to_scale.unwrap_or(1.0);
        let from_filter = if self.from_blur > 0 {
            format!("filter:blur({}px);", self.from_blur)
        } else {
            String::new()
        };
        let to_filter = if self.from_blur > 0 || self.to_blur > 0 {
            format!("filter:blur({}px);", self.to_blur)
        } else {
            String::new()
        };
        format!(
            "@keyframes ru-kf-{node_id}{{from{{opacity:{f_op};transform:translate3d({}px,{}px,0) scale({f_sc}) rotate({}deg);{from_filter}}}to{{opacity:{t_op};transform:translate3d({}px,{}px,0) scale({t_sc}) rotate({}deg);{to_filter}}}}}",
            self.from_x, self.from_y, self.from_rotate, self.to_x, self.to_y, self.to_rotate
        )
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MotionConfig {
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub duration_ms: u32,
    #[serde(default)]
    pub delay_ms: u32,
    #[serde(default)]
    pub easing: String,
    #[serde(default)]
    pub repeat: String,
    #[serde(default)]
    pub hover_effect: String,
    #[serde(default)]
    pub parallax_speed: i16,
    #[serde(default)]
    pub custom: Option<CustomKeyframe>,
}

impl MotionConfig {
    pub fn sanitize(&mut self) {
        if !known_preset(&self.preset) {
            self.preset.clear();
        }
        if !matches!(
            self.trigger.as_str(),
            "" | "load" | "scroll" | "parallax" | "loop"
        ) {
            self.trigger.clear();
        }
        if self.duration_ms > 0 {
            self.duration_ms = self.duration_ms.clamp(50, 10_000);
        }
        self.delay_ms = self.delay_ms.min(5_000);
        if !matches!(
            self.easing.as_str(),
            "" | "ease" | "ease-out" | "ease-in-out" | "linear" | "spring" | "bounce" | "snappy"
        ) {
            self.easing.clear();
        }
        if !matches!(self.repeat.as_str(), "" | "1" | "2" | "3" | "infinite") {
            self.repeat.clear();
        }
        if !HOVER_EFFECTS.contains(&self.hover_effect.as_str()) {
            self.hover_effect.clear();
        }
        self.parallax_speed = self.parallax_speed.clamp(-50, 50);
        if let Some(kf) = &mut self.custom {
            kf.sanitize();
        }
    }

    pub fn effective_preset<'a>(&'a self, legacy_motion: &'a str) -> &'a str {
        if !self.preset.is_empty() {
            &self.preset
        } else {
            legacy_motion
        }
    }

    pub fn css_vars(&self) -> String {
        let mut out = String::new();
        if self.duration_ms > 0 {
            out.push_str(&format!("--ru-dur:{}ms;", self.duration_ms));
        }
        if self.delay_ms > 0 {
            out.push_str(&format!("--ru-delay:{}ms;", self.delay_ms));
        }
        if !self.easing.is_empty() {
            let curve = match self.easing.as_str() {
                "spring" => "cubic-bezier(0.22, 1.32, 0.36, 1)",
                "bounce" => "cubic-bezier(0.34, 1.56, 0.64, 1)",
                "snappy" => "cubic-bezier(0.16, 1, 0.3, 1)",
                other => other,
            };
            out.push_str(&format!("--ru-ease:{curve};"));
        }
        if !self.repeat.is_empty() {
            out.push_str(&format!("--ru-iter:{};", self.repeat));
        }
        out
    }

    pub fn custom_css_rule(&self, node_id: &str) -> String {
        if self.preset != "custom" {
            return String::new();
        }
        let Some(kf) = &self.custom else {
            return String::new();
        };
        let mut out = kf.css_keyframes(node_id);
        out.push_str(&format!(
            "@media (prefers-reduced-motion:no-preference){{.ve-{node_id}{{animation:ru-kf-{node_id} var(--ru-dur,600ms) var(--ru-ease,cubic-bezier(0.16,1,0.3,1)) var(--ru-delay,0ms) var(--ru-iter,1) both;}}}}"
        ));
        out
    }

    pub fn classes(&self, legacy_motion: &str) -> String {
        let mut out = String::new();
        let preset = self.effective_preset(legacy_motion);
        if !preset.is_empty() {
            if preset != "custom" {
                out.push_str(" ve-motion-");
                out.push_str(preset);
            }
            if self.trigger == "scroll" {
                out.push_str(" ru-scroll-reveal");
            }
        }
        if !self.hover_effect.is_empty() {
            out.push_str(" ru-hover-");
            out.push_str(&self.hover_effect);
        }
        out
    }

    pub fn data_attrs(&self, legacy_motion: &str) -> String {
        let mut out = String::new();
        let preset = self.effective_preset(legacy_motion);
        if !preset.is_empty() && self.trigger == "scroll" {
            out.push_str(" data-ru-scroll=\"1\"");
        }
        if self.trigger == "parallax" && self.parallax_speed != 0 {
            out.push_str(&format!(" data-ru-parallax=\"{}\"", self.parallax_speed));
        }
        out
    }
}

pub fn known_preset(name: &str) -> bool {
    PRESETS.contains(&name)
}
