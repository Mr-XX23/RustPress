export const MOTION_PRESETS = [
  { id: "", label: "None", group: "None" },
  { id: "custom", label: "Custom Keyframe (From → To)", group: "Custom" },
  { id: "fade", label: "Fade In", group: "Entrance" },
  { id: "fade-up", label: "Fade Up", group: "Entrance" },
  { id: "fade-down", label: "Fade Down", group: "Entrance" },
  { id: "fade-left", label: "Fade Left", group: "Entrance" },
  { id: "fade-right", label: "Fade Right", group: "Entrance" },
  { id: "slide-up", label: "Slide Up", group: "Entrance" },
  { id: "slide-down", label: "Slide Down", group: "Entrance" },
  { id: "zoom-in", label: "Zoom In", group: "Entrance" },
  { id: "zoom-out", label: "Zoom Out", group: "Entrance" },
  { id: "bounce-in", label: "Bounce In", group: "Entrance" },
  { id: "blur-in", label: "Blur In", group: "Entrance" },
  { id: "flip-x", label: "Flip X", group: "Entrance" },
  { id: "flip-y", label: "Flip Y", group: "Entrance" },
  { id: "rotate-in", label: "Rotate In", group: "Entrance" },
  { id: "float", label: "Float Loop", group: "Continuous" },
  { id: "pulse", label: "Pulse Loop", group: "Continuous" },
  { id: "spin-slow", label: "Slow Spin", group: "Continuous" },
  { id: "shimmer", label: "Shimmer", group: "Continuous" },
];

export const HOVER_EFFECTS = [
  { id: "", label: "None" },
  { id: "lift", label: "Lift Up" },
  { id: "grow", label: "Scale Up" },
  { id: "glow", label: "Brand Glow" },
  { id: "tilt", label: "3D Tilt" },
  { id: "press", label: "Tactile Press" },
  { id: "shine", label: "Brighten" },
];

export const EASINGS = [
  { id: "", label: "Default" },
  { id: "snappy", label: "Snappy Out" },
  { id: "spring", label: "Spring Overshoot" },
  { id: "bounce", label: "Playful Bounce" },
  { id: "ease-out", label: "Ease Out" },
  { id: "ease-in-out", label: "Ease In Out" },
  { id: "linear", label: "Linear" },
];

export const GRADIENT_PRESETS = [
  { label: "None", value: "" },
  { label: "Midnight Royal", value: "linear-gradient(135deg, #0f172a 0%, #1e293b 55%, #1d4ed8 100%)" },
  { label: "Electric Blue", value: "linear-gradient(135deg, #2563eb 0%, #4f46e5 100%)" },
  { label: "Aurora Violet", value: "linear-gradient(135deg, #4f46e5 0%, #9333ea 100%)" },
  { label: "Emerald Glow", value: "linear-gradient(135deg, #059669 0%, #0ea5e9 100%)" },
  { label: "Sunset Coral", value: "linear-gradient(135deg, #f97316 0%, #ec4899 100%)" },
  { label: "Soft Cloud", value: "linear-gradient(180deg, #f8fafc 0%, #e2e8f0 100%)" },
];

export const SHADOW_PRESETS = [
  { label: "None", value: "" },
  { label: "Subtle", value: "0 1px 3px rgba(15, 23, 42, 0.08)" },
  { label: "Card", value: "0 4px 16px rgba(15, 23, 42, 0.08)" },
  { label: "Floating", value: "0 16px 40px rgba(15, 23, 42, 0.16)" },
  { label: "Brand Glow", value: "0 12px 32px rgba(59, 108, 244, 0.28)" },
];

export function uid() {
  return `n${Math.random().toString(36).slice(2, 7)}${Date.now().toString(36).slice(-3)}`;
}

export function normalizeDoc(raw) {
  const doc = raw && typeof raw === "object" ? structuredClone(raw) : {};
  doc.version = doc.version || 1;
  doc.mode = doc.mode === "mobile" ? "mobile" : "web";
  doc.layout = ["canvas", "full-width"].includes(doc.layout) ? doc.layout : "theme";
  doc.tokens = {
    primary: "#3b6cf4",
    secondary: "#6366f1",
    surface: "#ffffff",
    ink: "#0f172a",
    muted: "#64748b",
    radius: "14px",
    ...(doc.tokens || {}),
  };
  doc.settings = doc.settings || {};
  doc.elements = Array.isArray(doc.elements) ? doc.elements.map(normalizeNode) : [];
  return doc;
}

export function normalizeNode(node) {
  return {
    id: node.id || uid(),
    name: node.name || "",
    kind: node.kind || "widget",
    widget: node.widget || "",
    locked: Boolean(node.locked),
    settings: { ...(node.settings || {}) },
    style: {
      desktop: { ...(node.style?.desktop || {}) },
      tablet: { ...(node.style?.tablet || {}) },
      mobile: { ...(node.style?.mobile || {}) },
    },
    states: {
      hover: { ...(node.states?.hover || {}) },
      focus: { ...(node.states?.focus || {}) },
      active: { ...(node.states?.active || {}) },
    },
    motion: {
      preset: "",
      trigger: "",
      duration_ms: 0,
      delay_ms: 0,
      easing: "",
      repeat: "",
      hover_effect: "",
      parallax_speed: 0,
      custom: node.motion?.custom ? { ...node.motion.custom } : null,
      ...(node.motion || {}),
    },
    children: Array.isArray(node.children) ? node.children.map(normalizeNode) : [],
  };
}

export function cloneWithFreshIds(node) {
  const copy = normalizeNode(structuredClone(node));
  copy.id = uid();
  copy.children = copy.children.map(cloneWithFreshIds);
  return copy;
}

export function makeWidget(widget) {
  const settings = { text: widget === "heading" ? "Build something remarkable" : "Edit this text in the canvas or inspector." };
  if (widget === "heading") settings.tag = "h2";
  if (widget === "button") {
    settings.text = "Get Started";
    settings.href = "/";
  }
  if (widget === "badge") settings.text = "New Release";
  if (widget === "card") {
    settings.text = "Feature Card";
    settings.body = "Crisp, responsive card ready for web and React Native.";
    settings.label = "Learn more";
    settings.href = "/";
  }
  if (widget === "app-bar") {
    settings.text = "My App";
    settings.label = "Profile";
    settings.href = "/profile";
  }
  if (widget === "bottom-nav") {
    settings.items = "Home|/\nExplore|/explore\nSaved|/saved\nProfile|/profile";
  }
  if (widget === "input") {
    settings.text = "Email address";
    settings.body = "you@example.com";
  }
  if (widget === "switch") {
    settings.text = "Push notifications";
  }
  if (widget === "icon-box") {
    settings.text = "Lightning Fast";
    settings.body = "Compiled by Rust with zero runtime bloat.";
    settings.icon = "star";
  }
  if (widget === "cta") {
    settings.text = "Ready to launch?";
    settings.body = "Publish straight to RustPress or export to React Native.";
    settings.label = "Launch Now";
    settings.href = "/";
  }
  if (widget === "price-table") {
    settings.text = "Pro Plan";
    settings.price = "$29/mo";
    settings.body = "Unlimited pages\nMotion Studio\nReact Native export";
    settings.label = "Choose Pro";
    settings.href = "/";
  }
  if (widget === "alert") {
    settings.text = "Heads up";
    settings.body = "This callout works across web and mobile.";
  }
  if (widget === "image") {
    settings.src = "";
    settings.alt = "Image";
  }
  if (["tabs", "accordion", "toggle", "icon-list", "gallery", "slides", "form", "price-list", "social"].includes(widget)) {
    settings.items =
      widget === "form"
        ? "text|Name|name\nemail|Email|email\ntextarea|Message|message"
        : "First Item|Details for the first item.\nSecond Item|Details for the second item.";
  }
  if (widget === "counter" || widget === "progress") {
    settings.number = "85";
    settings.text = widget === "counter" ? "Active Sites" : "Completion";
  }
  if (widget === "rating") settings.number = "5";
  if (widget === "spacer") settings.size = "32";
  if (widget === "icon") {
    settings.icon = "sparkles";
    settings.size = "18";
  }
  if (widget === "sparkline") {
    settings.items = "4,6,3,10,5,8,4,12,6,14";
    settings.accent = "#3e4fd4";
    settings.label = "3 runs · 14d ago";
  }
  if (widget === "timeline") {
    settings.items =
      "#10b981|9:02 AM|Co-founder ran 3 times via MCP\n#3e4fd4|10:40 AM|Rohan persona set · 15 skills attached";
  }
  if (widget === "avatar") {
    settings.text = "alex@studio.dev";
    settings.body = "Workspace Admin";
    settings.initials = "A";
    settings.bg = "#eef0fc";
    settings.color = "#3e4fd4";
  }
  if (widget === "filter-chips") {
    settings.items = "All, Published, Draft, Archived";
  }
  return normalizeNode({
    id: uid(),
    name: widgetLabel(widget),
    kind: "widget",
    widget,
    settings,
  });
}

export function makeColumn(width = 100) {
  return normalizeNode({
    id: uid(),
    name: `Column (${width}%)`,
    kind: "column",
    settings: { width: String(width) },
  });
}

export function makeSection(columns = 1) {
  return normalizeNode({
    id: uid(),
    name: columns > 1 ? `${columns}-Column Section` : "Section",
    kind: "section",
    style: { desktop: { padding: "32px 20px", gap: "16px" }, tablet: {}, mobile: {} },
    children: Array.from({ length: columns }, () => makeColumn(Math.round(100 / columns))),
  });
}

export function makeContainer(layout = "flex") {
  const desktop =
    layout === "grid"
      ? {
          display: "grid",
          grid_template_columns: "repeat(3, minmax(0, 1fr))",
          gap: "16px",
          padding: "16px",
        }
      : {
          display: "flex",
          flex_direction: "row",
          align_items: "center",
          justify_content: "space-between",
          gap: "16px",
          padding: "16px",
        };
  return normalizeNode({
    id: uid(),
    name: layout === "grid" ? "Grid Container" : "Flex Container",
    kind: "container",
    style: {
      desktop,
      tablet: {},
      mobile: layout === "grid" ? { grid_template_columns: "1fr" } : { flex_direction: "column" },
    },
  });
}

export function widgetLabel(id) {
  return id
    .split("-")
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" ");
}

export function nodeLabel(node) {
  if (node.name) return node.name;
  if (node.kind === "widget") return widgetLabel(node.widget);
  return node.kind.charAt(0).toUpperCase() + node.kind.slice(1);
}

export function findNode(nodes, id) {
  for (const node of nodes) {
    if (node.id === id) return node;
    const found = findNode(node.children || [], id);
    if (found) return found;
  }
  return null;
}

export function findParentList(nodes, id) {
  for (let i = 0; i < nodes.length; i++) {
    if (nodes[i].id === id) return { list: nodes, index: i, parent: null };
    const sub = findParentListIn(nodes[i], id);
    if (sub) return sub;
  }
  return null;
}

function findParentListIn(parent, id) {
  const list = parent.children || [];
  for (let i = 0; i < list.length; i++) {
    if (list[i].id === id) return { list, index: i, parent };
    const sub = findParentListIn(list[i], id);
    if (sub) return sub;
  }
  return null;
}

export function isDescendant(nodes, ancestorId, targetId) {
  const anc = findNode(nodes, ancestorId);
  if (!anc) return false;
  return Boolean(findNode(anc.children || [], targetId));
}

export function canAcceptChildren(node) {
  return node && (node.kind === "section" || node.kind === "container" || node.kind === "column");
}

export function resolveEffectiveStyle(node, device, activeState) {
  const merged = { ...(node.style?.desktop || {}) };
  if (device === "tablet" || device === "mobile") {
    Object.assign(merged, node.style?.tablet || {});
  }
  if (device === "mobile") {
    Object.assign(merged, node.style?.mobile || {});
  }
  if (activeState && activeState !== "normal") {
    Object.assign(merged, node.states?.[activeState] || {});
  }
  return merged;
}

const INNER_STYLE_KEYS = new Set([
  "background",
  "background_gradient",
  "color",
  "padding",
  "padding_top",
  "padding_right",
  "padding_bottom",
  "padding_left",
  "border_width",
  "border_style",
  "border_color",
  "border_top",
  "border_right",
  "border_bottom",
  "border_left",
  "border_radius",
  "box_shadow",
  "font_size",
  "font_weight",
  "font_family",
  "line_height",
  "letter_spacing",
  "white_space",
  "width",
  "height",
  "min_height",
]);

export function splitWidgetStyle(widget, map) {
  const outer = {};
  const inner = {};
  const targetsInner =
    widget === "button" ||
    widget === "badge" ||
    widget === "icon" ||
    widget === "bottom-nav" ||
    widget === "input";
  for (const [k, v] of Object.entries(map || {})) {
    const outerForInput = widget === "input" && (k === "width" || k === "max_width");
    if (targetsInner && !outerForInput && INNER_STYLE_KEYS.has(k)) inner[k] = v;
    else outer[k] = v;
  }
  return { outer, inner };
}

export function styleToCssObject(map, motion) {
  const out = {};
  const transforms = [];
  for (const [k, raw] of Object.entries(map || {})) {
    const v = String(raw || "").trim();
    if (!v || k === "hide" || k === "motion" || k === "custom_css") continue;
    if (k === "font_family") {
      out.fontFamily =
        v === "mono"
          ? "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
          : v === "serif"
            ? "Georgia, Cambria, serif"
            : v === "sans"
              ? '"Plus Jakarta Sans", Inter, system-ui, sans-serif'
              : v;
      continue;
    }
    if (k === "background_gradient") {
      out.backgroundImage = v;
      continue;
    }
    if (k === "background_image") {
      out.backgroundImage = `url("${v}")`;
      continue;
    }
    if (k === "filter_blur") {
      out.filter = `blur(${v}px)`;
      continue;
    }
    if (k === "backdrop_blur") {
      out.backdropFilter = `blur(${v}px)`;
      out.WebkitBackdropFilter = `blur(${v}px)`;
      continue;
    }
    if (k === "transform_translate_x") {
      transforms.push(`translateX(${v})`);
      continue;
    }
    if (k === "transform_translate_y") {
      transforms.push(`translateY(${v})`);
      continue;
    }
    if (k === "transform_scale") {
      transforms.push(`scale(${v})`);
      continue;
    }
    if (k === "transform_rotate") {
      transforms.push(`rotate(${v}deg)`);
      continue;
    }
    const camel = k.replace(/_([a-z])/g, (_, ch) => ch.toUpperCase());
    if ((k === "border_width" || k === "border_color") && !map.border_style) {
      out.borderStyle = "solid";
    }
    out[camel] = v;
  }
  if (transforms.length > 0) {
    out.transform = transforms.join(" ");
  }
  if (motion?.duration_ms > 0) out["--ru-dur"] = `${motion.duration_ms}ms`;
  if (motion?.delay_ms > 0) out["--ru-delay"] = `${motion.delay_ms}ms`;
  if (motion?.easing) {
    const curves = {
      spring: "cubic-bezier(0.22, 1.32, 0.36, 1)",
      bounce: "cubic-bezier(0.34, 1.56, 0.64, 1)",
      snappy: "cubic-bezier(0.16, 1, 0.3, 1)",
    };
    out["--ru-ease"] = curves[motion.easing] || motion.easing;
  }
  if (motion?.repeat) out["--ru-iter"] = motion.repeat;
  return out;
}
