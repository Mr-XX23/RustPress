import React, { useState } from "react";
import { Clipboard, ClipboardPaste, Image, Lock, Play, Sparkles, Sliders, Type, Unlock } from "lucide-react";
import {
  EASINGS,
  GRADIENT_PRESETS,
  HOVER_EFFECTS,
  MOTION_PRESETS,
  SHADOW_PRESETS,
  nodeLabel,
} from "./schema.js";

function Section({ title, defaultOpen = false, children }) {
  return (
    <details className="rusto-acc" open={defaultOpen}>
      <summary>{title}</summary>
      <div className="rusto-acc-body">{children}</div>
    </details>
  );
}

function Row({ label, children }) {
  return (
    <label className="rusto-field">
      <span>{label}</span>
      {children}
    </label>
  );
}

export function Inspector({
  node,
  doc,
  icons,
  postTypes,
  device,
  activeState,
  hasCopiedStyle,
  onSetState,
  onCopyStyle,
  onPasteStyle,
  onUpdateNode,
  onUpdateStyle,
  onUpdateMotion,
  onUpdateCustomKf,
  onOpenMedia,
  onReplayMotion,
}) {
  const [tab, setTab] = useState("content");

  if (!node) {
    return (
      <aside className="rusto-inspector">
        <div className="rusto-inspector-empty">
          <h3>Page Inspector</h3>
          <p className="rusto-muted">
            Select any section, container, column, or widget on the canvas to edit its Content, Style, States, and Motion.
          </p>
          <div className="rusto-tip-list">
            <div><strong>Double-click</strong> any text on the canvas to edit inline.</div>
            <div><strong>Drag &amp; drop</strong> elements from the left dock onto containers.</div>
            <div><strong>Ctrl+S</strong> saves · <strong>Ctrl+Z</strong> undoes · <strong>Ctrl+D</strong> duplicates.</div>
          </div>
        </div>
      </aside>
    );
  }

  const styleMap =
    activeState === "normal"
      ? node.style?.[device === "custom" ? "desktop" : device] || {}
      : node.states?.[activeState] || {};

  const sVal = (key) => styleMap[key] || "";
  const setStyle = (key, value) => onUpdateStyle(node.id, key, value);
  const setSetting = (key, value) =>
    onUpdateNode(node.id, (n) => {
      n.settings[key] = value;
    });

  const bpLabel = device === "custom" ? "desktop" : device;

  return (
    <aside className="rusto-inspector">
      <div className="rusto-insp-head">
        <div className="rusto-insp-title">
          <span className="rusto-insp-kind">{node.kind === "widget" ? node.widget : node.kind}</span>
          <strong>{nodeLabel(node)}</strong>
        </div>
        <div className="rusto-insp-actions">
          <button
            type="button"
            className="rusto-icon-btn"
            title="Copy style & motion"
            onClick={() => onCopyStyle(node.id)}
          >
            <Clipboard size={13} />
          </button>
          <button
            type="button"
            className="rusto-icon-btn"
            title="Paste style & motion"
            disabled={!hasCopiedStyle}
            onClick={() => onPasteStyle(node.id)}
          >
            <ClipboardPaste size={13} />
          </button>
          <button
            type="button"
            className="rusto-icon-btn"
            title={node.locked ? "Unlock layer" : "Lock layer"}
            onClick={() =>
              onUpdateNode(node.id, (n) => {
                n.locked = !n.locked;
              })
            }
          >
            {node.locked ? <Lock size={14} /> : <Unlock size={14} />}
          </button>
        </div>
      </div>

      <div className="rusto-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "content"}
          onClick={() => setTab("content")}
        >
          <Type size={13} /> Content
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "style"}
          onClick={() => setTab("style")}
        >
          <Sliders size={13} /> Style
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "motion"}
          onClick={() => setTab("motion")}
        >
          <Sparkles size={13} /> Motion
        </button>
      </div>

      <div className="rusto-insp-scroll">
        {tab === "content" ? (
          <div className="rusto-tab-pane">
            <Row label="Layer name">
              <input
                value={node.name || ""}
                placeholder={nodeLabel(node)}
                onChange={(e) =>
                  onUpdateNode(node.id, (n) => {
                    n.name = e.target.value;
                  })
                }
              />
            </Row>

            {node.kind === "container" ? (
              <>
                <div className="rusto-grid-2">
                  <Row label="Container role">
                    <select
                      value={node.settings.role || ""}
                      onChange={(e) => setSetting("role", e.target.value)}
                    >
                      <option value="">Normal Container</option>
                      <option value="carousel">Carousel / Marquee</option>
                      <option value="modal">Modal Dialog</option>
                      <option value="drawer">Slide-Over Drawer</option>
                      <option value="sidebar">Responsive Mobile Sidebar</option>
                    </select>
                  </Row>
                  {node.settings.role === "drawer" ? (
                    <Row label="Drawer side">
                      <select
                        value={node.settings.drawer_side || "right"}
                        onChange={(e) => setSetting("drawer_side", e.target.value)}
                      >
                        <option value="right">Right</option>
                        <option value="left">Left</option>
                      </select>
                    </Row>
                  ) : (
                    <Row label="Container ID (for triggers)">
                      <input value={node.id} readOnly />
                    </Row>
                  )}
                </div>
                {node.settings.role === "carousel" ? (
                  <div className="rusto-grid-2">
                    <Row label="Carousel style">
                      <select
                        value={node.settings.carousel_mode || "snap"}
                        onChange={(e) => setSetting("carousel_mode", e.target.value)}
                      >
                        <option value="snap">Card Carousel</option>
                        <option value="center">Centered Showcase</option>
                        <option value="marquee">Logo Marquee (Auto)</option>
                      </select>
                    </Row>
                    <Row label="Slides per view">
                      <select
                        value={node.settings.slides_per_view || "3"}
                        onChange={(e) => setSetting("slides_per_view", e.target.value)}
                      >
                        <option value="1">1</option>
                        <option value="2">2</option>
                        <option value="3">3</option>
                        <option value="4">4</option>
                        <option value="5">5</option>
                        <option value="6">6</option>
                        <option value="auto">Auto</option>
                      </select>
                    </Row>
                    <Row label="Arrows">
                      <select
                        value={node.settings.show_arrows || (node.settings.carousel_mode === "marquee" ? "no" : "yes")}
                        onChange={(e) => setSetting("show_arrows", e.target.value)}
                      >
                        <option value="yes">Show</option>
                        <option value="no">Hide</option>
                      </select>
                    </Row>
                    <Row label="Dots">
                      <select
                        value={node.settings.show_dots || (node.settings.carousel_mode === "marquee" ? "no" : "yes")}
                        onChange={(e) => setSetting("show_dots", e.target.value)}
                      >
                        <option value="yes">Show</option>
                        <option value="no">Hide</option>
                      </select>
                    </Row>
                    <Row label="Autoplay (ms)">
                      <select
                        value={node.settings.autoplay_ms || "0"}
                        onChange={(e) => setSetting("autoplay_ms", e.target.value)}
                      >
                        <option value="0">Off</option>
                        <option value="2500">2.5s</option>
                        <option value="3500">3.5s</option>
                        <option value="4500">4.5s</option>
                        <option value="6000">6s</option>
                      </select>
                    </Row>
                    <Row label="Alignment">
                      <select
                        value={node.settings.carousel_align || "start"}
                        onChange={(e) => setSetting("carousel_align", e.target.value)}
                      >
                        <option value="start">Start</option>
                        <option value="center">Center</option>
                      </select>
                    </Row>
                  </div>
                ) : null}
                <div className="rusto-grid-2">
                  <Row label="CMS Collection Loop">
                    <select
                      value={node.settings.collection || ""}
                      onChange={(e) => setSetting("collection", e.target.value)}
                    >
                      <option value="">None (static children)</option>
                      {(postTypes && postTypes.length
                        ? postTypes
                        : [
                            { slug: "post", label: "Posts" },
                            { slug: "page", label: "Pages" },
                            { slug: "all", label: "All Published Content" },
                          ]
                      ).map((pt) => (
                        <option key={pt.slug} value={pt.slug}>
                          {pt.label} ({pt.slug})
                        </option>
                      ))}
                    </select>
                  </Row>
                  {node.settings.collection ? (
                    <Row label="Max items">
                      <input
                        type="number"
                        min="1"
                        max="50"
                        value={node.settings.limit || "12"}
                        onChange={(e) => setSetting("limit", e.target.value)}
                      />
                    </Row>
                  ) : null}
                </div>
              </>
            ) : null}

            {node.kind === "column" ? (
              <Row label={`Column width (${node.settings.width || 100}%)`}>
                <input
                  type="range"
                  min="15"
                  max="100"
                  step="5"
                  value={node.settings.width || "100"}
                  onChange={(e) => setSetting("width", e.target.value)}
                />
              </Row>
            ) : null}

            {node.kind === "widget" ? (
              <>
                {node.widget === "heading" ? (
                  <Row label="HTML tag">
                    <select
                      value={node.settings.tag || "h2"}
                      onChange={(e) => setSetting("tag", e.target.value)}
                    >
                      {["h1", "h2", "h3", "h4", "h5", "h6"].map((t) => (
                        <option key={t} value={t}>
                          {t.toUpperCase()}
                        </option>
                      ))}
                    </select>
                  </Row>
                ) : null}

                {!["divider", "spacer", "html", "bottom-nav", "posts", "nav-menu", "search"].includes(node.widget) ? (
                  <Row label={node.widget === "text" ? "Text" : "Title / Label"}>
                    {node.widget === "text" || node.widget === "blockquote" ? (
                      <textarea
                        rows={4}
                        value={node.settings.text || ""}
                        onChange={(e) => setSetting("text", e.target.value)}
                      />
                    ) : (
                      <input
                        value={node.settings.text || ""}
                        onChange={(e) => setSetting("text", e.target.value)}
                      />
                    )}
                  </Row>
                ) : null}

                {["card", "icon-box", "image-box", "cta", "alert", "price-table", "testimonial", "flip-box", "input"].includes(
                  node.widget,
                ) ? (
                  <Row label={node.widget === "input" ? "Placeholder" : "Body / Description"}>
                    <textarea
                      rows={3}
                      value={node.settings.body || ""}
                      onChange={(e) => setSetting("body", e.target.value)}
                    />
                  </Row>
                ) : null}

                {node.widget === "price-table" ? (
                  <Row label="Price">
                    <input
                      value={node.settings.price || ""}
                      placeholder="$29/mo"
                      onChange={(e) => setSetting("price", e.target.value)}
                    />
                  </Row>
                ) : null}

                {["button", "card", "cta", "price-table", "app-bar"].includes(node.widget) ? (
                  <>
                    {node.widget === "button" ? (
                      <div className="rusto-grid-2">
                        <Row label="Variant">
                          <select
                            value={node.settings.variant || "primary"}
                            onChange={(e) => setSetting("variant", e.target.value)}
                          >
                            <option value="primary">Primary</option>
                            <option value="secondary">Secondary</option>
                            <option value="outline">Outline</option>
                            <option value="ghost">Ghost</option>
                            <option value="white">White</option>
                          </select>
                        </Row>
                        <Row label="Leading Lucide Icon">
                          <select
                            value={node.settings.icon || ""}
                            onChange={(e) => setSetting("icon", e.target.value)}
                          >
                            <option value="">None</option>
                            {(icons || []).map((ic) => (
                              <option key={ic.id} value={ic.id}>
                                {ic.label}
                              </option>
                            ))}
                          </select>
                        </Row>
                        <Row label="Click action">
                          <select
                            value={node.settings.action || ""}
                            onChange={(e) => setSetting("action", e.target.value)}
                          >
                            <option value="">Navigate to Link URL</option>
                            <option value="open-dialog">Open Modal / Drawer</option>
                            <option value="close-dialog">Close Dialog</option>
                            <option value="toggle-sidebar">Toggle Mobile Sidebar</option>
                          </select>
                        </Row>
                        {node.settings.action === "open-dialog" || node.settings.action === "toggle-sidebar" ? (
                          <Row label="Target container ID">
                            <input
                              value={node.settings.target || ""}
                              placeholder="e.g. c12"
                              onChange={(e) => setSetting("target", e.target.value)}
                            />
                          </Row>
                        ) : null}
                      </div>
                    ) : (
                      <Row label="Action button label">
                        <input
                          value={node.settings.label || ""}
                          placeholder="Optional button label"
                          onChange={(e) => setSetting("label", e.target.value)}
                        />
                      </Row>
                    )}
                    <Row label="Link URL">
                      <input
                        value={node.settings.href || ""}
                        placeholder="#anchor, /path, or https://"
                        onChange={(e) => setSetting("href", e.target.value)}
                      />
                    </Row>
                  </>
                ) : null}

                {node.widget === "input" ? (
                  <div className="rusto-grid-2">
                    <Row label="Prefix Lucide Icon">
                      <select
                        value={node.settings.icon || ""}
                        onChange={(e) => setSetting("icon", e.target.value)}
                      >
                        <option value="">None</option>
                        {(icons || []).map((ic) => (
                          <option key={ic.id} value={ic.id}>
                            {ic.label}
                          </option>
                        ))}
                      </select>
                    </Row>
                    <Row label="Shortcut badge (kbd)">
                      <input
                        value={node.settings.kbd || ""}
                        placeholder="Ctrl K"
                        onChange={(e) => setSetting("kbd", e.target.value)}
                      />
                    </Row>
                    <Row label="Live filter target">
                      <input
                        value={node.settings.filter_target || ""}
                        placeholder="auto or container ID"
                        onChange={(e) => setSetting("filter_target", e.target.value)}
                      />
                    </Row>
                  </div>
                ) : null}

                {node.widget === "progress" ? (
                  <div className="rusto-grid-2">
                    <Row label="Right label">
                      <input
                        value={node.settings.label_right || ""}
                        placeholder="128 of 500 used"
                        onChange={(e) => setSetting("label_right", e.target.value)}
                      />
                    </Row>
                    <Row label="Sub caption">
                      <input
                        value={node.settings.body || ""}
                        placeholder="26% Used"
                        onChange={(e) => setSetting("body", e.target.value)}
                      />
                    </Row>
                    <Row label="Fill color">
                      <input
                        value={node.settings.fill_color || ""}
                        placeholder="#3e4fd4"
                        onChange={(e) => setSetting("fill_color", e.target.value)}
                      />
                    </Row>
                    <Row label="Track color">
                      <input
                        value={node.settings.track_color || ""}
                        placeholder="#e1e3ee"
                        onChange={(e) => setSetting("track_color", e.target.value)}
                      />
                    </Row>
                  </div>
                ) : null}

                {node.widget === "sparkline" ? (
                  <>
                    <Row label="Bar values (comma separated)">
                      <input
                        value={node.settings.items || ""}
                        placeholder="4,6,3,10,5,8,4,12,6,14"
                        onChange={(e) => setSetting("items", e.target.value)}
                      />
                    </Row>
                    <div className="rusto-grid-2">
                      <Row label="Peak color">
                        <input
                          value={node.settings.accent || ""}
                          placeholder="#3e4fd4"
                          onChange={(e) => setSetting("accent", e.target.value)}
                        />
                      </Row>
                      <Row label="Right label">
                        <input
                          value={node.settings.label || ""}
                          placeholder="3 runs · 14d ago"
                          onChange={(e) => setSetting("label", e.target.value)}
                        />
                      </Row>
                    </div>
                  </>
                ) : null}

                {node.widget === "avatar" ? (
                  <div className="rusto-grid-2">
                    <Row label="Initials">
                      <input
                        value={node.settings.initials || ""}
                        placeholder="S"
                        onChange={(e) => setSetting("initials", e.target.value)}
                      />
                    </Row>
                    <Row label="Subtitle">
                      <input
                        value={node.settings.body || ""}
                        placeholder="via MyGentic"
                        onChange={(e) => setSetting("body", e.target.value)}
                      />
                    </Row>
                  </div>
                ) : null}

                {["image", "card", "image-box", "video", "audio", "site-logo"].includes(node.widget) ? (
                  <Row label="Media URL">
                    <div className="rusto-media-row">
                      <input
                        value={node.settings.src || ""}
                        placeholder="/uploads/... or https://..."
                        onChange={(e) => setSetting("src", e.target.value)}
                      />
                      <button
                        type="button"
                        className="rusto-btn-sm"
                        onClick={() => onOpenMedia((url) => setSetting("src", url))}
                      >
                        <Image size={13} /> Pick
                      </button>
                    </div>
                  </Row>
                ) : null}

                {["image", "image-box"].includes(node.widget) ? (
                  <Row label="Alt text">
                    <input
                      value={node.settings.alt || ""}
                      onChange={(e) => setSetting("alt", e.target.value)}
                    />
                  </Row>
                ) : null}

                {["icon", "icon-box"].includes(node.widget) ? (
                  <div className="rusto-grid-2">
                    <Row label="Lucide Icon">
                      <select
                        value={node.settings.icon || "sparkles"}
                        onChange={(e) => setSetting("icon", e.target.value)}
                      >
                        {(icons || []).map((ic) => (
                          <option key={ic.id} value={ic.id}>
                            {ic.label}
                          </option>
                        ))}
                      </select>
                    </Row>
                    {node.widget === "icon" ? (
                      <Row label="Icon size (px)">
                        <input
                          type="number"
                          min="10"
                          max="48"
                          value={node.settings.size || "18"}
                          onChange={(e) => setSetting("size", e.target.value)}
                        />
                      </Row>
                    ) : null}
                  </div>
                ) : null}

                {["counter", "progress", "rating", "spacer"].includes(node.widget) ? (
                  <Row label={node.widget === "spacer" ? "Height (px)" : "Value"}>
                    <input
                      type="number"
                      value={node.widget === "spacer" ? node.settings.size || "32" : node.settings.number || "70"}
                      onChange={(e) =>
                        setSetting(node.widget === "spacer" ? "size" : "number", e.target.value)
                      }
                    />
                  </Row>
                ) : null}

                {node.widget === "pledge" ? (
                  <>
                    <Row label="Preset amounts (USD, comma-separated)">
                      <input
                        value={node.settings.items || ""}
                        placeholder="25, 50, 100, 250"
                        onChange={(e) => setSetting("items", e.target.value)}
                      />
                    </Row>
                    <div className="rusto-grid-2">
                      <Row label="Payment mode">
                        <select
                          value={node.settings.payment_mode || "pledge"}
                          onChange={(e) => setSetting("payment_mode", e.target.value)}
                        >
                          <option value="pledge">Instant Pledge (Auto-Updates Raised)</option>
                          <option value="stripe">Stripe Checkout (requires key)</option>
                        </select>
                      </Row>
                      <Row label="Button prefix">
                        <input
                          value={node.settings.label || ""}
                          placeholder="Fund"
                          onChange={(e) => setSetting("label", e.target.value)}
                        />
                      </Row>
                    </div>
                    <Row label="Target Campaign Post ID (blank = current page)">
                      <input
                        value={node.settings.target_post_id || ""}
                        placeholder="Auto from current project"
                        onChange={(e) => setSetting("target_post_id", e.target.value)}
                      />
                    </Row>
                    <Row label="Thank-you message">
                      <input
                        value={node.settings.body || ""}
                        placeholder="Thank you for backing this campaign!"
                        onChange={(e) => setSetting("body", e.target.value)}
                      />
                    </Row>
                  </>
                ) : null}

                {node.widget === "filter-chips" ? (
                  <div className="rusto-grid-2">
                    <Row label="Chip style">
                      <select
                        value={node.settings.variant || "segmented"}
                        onChange={(e) => setSetting("variant", e.target.value)}
                      >
                        <option value="segmented">Segmented Bar</option>
                        <option value="pills">Pills (Horizontal Swipe)</option>
                      </select>
                    </Row>
                    <Row label="Filter target ID">
                      <input
                        value={node.settings.filter_target || ""}
                        placeholder="auto or container ID"
                        onChange={(e) => setSetting("filter_target", e.target.value)}
                      />
                    </Row>
                  </div>
                ) : null}

                {["tabs", "accordion", "toggle", "icon-list", "gallery", "slides", "form", "price-list", "social", "bottom-nav", "timeline", "filter-chips"].includes(
                  node.widget,
                ) ? (
                  <Row
                    label={
                      node.widget === "bottom-nav"
                        ? "Tabs (Label|/href|icon|active)"
                        : "Items (one per line, pipe-separated)"
                    }
                  >
                    <textarea
                      rows={5}
                      placeholder={
                        node.widget === "bottom-nav"
                          ? "Home|/|home|1\nExplore|/explore|compass|0"
                          : ""
                      }
                      value={node.settings.items || ""}
                      onChange={(e) => setSetting("items", e.target.value)}
                    />
                  </Row>
                ) : null}

                {node.widget === "html" ? (
                  <Row label="Sanitized HTML">
                    <textarea
                      rows={6}
                      value={node.settings.html || ""}
                      onChange={(e) => setSetting("html", e.target.value)}
                    />
                  </Row>
                ) : null}

                <Row label="Dynamic CMS binding">
                  <select
                    value={node.settings.dynamic || ""}
                    onChange={(e) => setSetting("dynamic", e.target.value)}
                  >
                    <option value="">Static (or &#123;&#123;title&#125;&#125; / &#123;&#123;field.key&#125;&#125;)</option>
                    <option value="post_title">Page Title</option>
                    <option value="post_excerpt">Page Excerpt</option>
                    <option value="site_title">Site Title</option>
                    <option value="author">Author Name</option>
                    <option value="item_title">Loop Item Title</option>
                    <option value="item_excerpt">Loop Item Excerpt</option>
                    <option value="item_type">Loop Item Post Type</option>
                    <option value="item_slug">Loop Item Slug</option>
                    <option value="item_date">Loop Item Date</option>
                  </select>
                </Row>
              </>
            ) : null}
          </div>
        ) : null}

        {tab === "style" ? (
          <div className="rusto-tab-pane">
            <div className="rusto-state-bar">
              <span className="rusto-bp-pill">{bpLabel}</span>
              <div className="rusto-seg">
                {["normal", "hover", "focus", "active"].map((st) => (
                  <button
                    key={st}
                    type="button"
                    className={activeState === st ? "is-active" : ""}
                    onClick={() => onSetState(st)}
                  >
                    {st}
                  </button>
                ))}
              </div>
            </div>

            <Section title="Layout & Flex / Grid" defaultOpen>
              <div className="rusto-grid-2">
                <Row label="Display">
                  <select value={sVal("display")} onChange={(e) => setStyle("display", e.target.value)}>
                    <option value="">Default</option>
                    <option value="block">Block</option>
                    <option value="flex">Flex</option>
                    <option value="inline-flex">Inline Flex</option>
                    <option value="grid">Grid</option>
                    <option value="none">None</option>
                  </select>
                </Row>
                <Row label="Direction">
                  <select
                    value={sVal("flex_direction")}
                    onChange={(e) => setStyle("flex_direction", e.target.value)}
                  >
                    <option value="">Default</option>
                    <option value="row">Row →</option>
                    <option value="column">Column ↓</option>
                    <option value="row-reverse">Row Reverse</option>
                    <option value="column-reverse">Col Reverse</option>
                  </select>
                </Row>
                <Row label="Justify">
                  <select
                    value={sVal("justify_content")}
                    onChange={(e) => setStyle("justify_content", e.target.value)}
                  >
                    <option value="">Default</option>
                    <option value="flex-start">Start</option>
                    <option value="center">Center</option>
                    <option value="flex-end">End</option>
                    <option value="space-between">Space Between</option>
                    <option value="space-around">Space Around</option>
                  </select>
                </Row>
                <Row label="Align">
                  <select value={sVal("align_items")} onChange={(e) => setStyle("align_items", e.target.value)}>
                    <option value="">Default</option>
                    <option value="stretch">Stretch</option>
                    <option value="flex-start">Start</option>
                    <option value="center">Center</option>
                    <option value="flex-end">End</option>
                  </select>
                </Row>
              </div>
              <Row label="Grid columns (CSS tracks)">
                <input
                  value={sVal("grid_template_columns")}
                  placeholder="e.g. 236px minmax(0, 1fr)"
                  onChange={(e) => setStyle("grid_template_columns", e.target.value)}
                />
              </Row>
              <div className="rusto-chip-row">
                {[
                  ["2-col", "repeat(2, minmax(0, 1fr))"],
                  ["3-col", "repeat(3, minmax(0, 1fr))"],
                  ["4-col", "repeat(4, minmax(0, 1fr))"],
                  ["Sidebar", "236px minmax(0, 1fr)"],
                  ["Rail", "minmax(0, 1fr) 340px"],
                ].map(([lbl, val]) => (
                  <button key={lbl} type="button" className="rusto-chip" onClick={() => setStyle("grid_template_columns", val)}>
                    {lbl}
                  </button>
                ))}
              </div>
              <div className="rusto-grid-2">
                <Row label="Flex grow">
                  <input value={sVal("flex_grow")} placeholder="0 or 1" onChange={(e) => setStyle("flex_grow", e.target.value)} />
                </Row>
                <Row label="Flex shrink">
                  <input value={sVal("flex_shrink")} placeholder="0 or 1" onChange={(e) => setStyle("flex_shrink", e.target.value)} />
                </Row>
                <Row label="Gap">
                  <input value={sVal("gap")} placeholder="16px" onChange={(e) => setStyle("gap", e.target.value)} />
                </Row>
                <Row label="Overflow">
                  <select value={sVal("overflow")} onChange={(e) => setStyle("overflow", e.target.value)}>
                    <option value="">Default</option>
                    <option value="visible">Visible</option>
                    <option value="hidden">Hidden</option>
                    <option value="auto">Auto</option>
                  </select>
                </Row>
                <Row label="Horizontal scroll">
                  <select value={sVal("overflow_x")} onChange={(e) => setStyle("overflow_x", e.target.value)}>
                    <option value="">Default</option>
                    <option value="auto">Auto (Swipe)</option>
                    <option value="hidden">Hidden</option>
                    <option value="scroll">Scroll</option>
                  </select>
                </Row>
                <Row label="Width">
                  <input value={sVal("width")} placeholder="auto / 100%" onChange={(e) => setStyle("width", e.target.value)} />
                </Row>
                <Row label="Max width">
                  <input value={sVal("max_width")} placeholder="1200px" onChange={(e) => setStyle("max_width", e.target.value)} />
                </Row>
                <Row label="Min height">
                  <input value={sVal("min_height")} placeholder="0px" onChange={(e) => setStyle("min_height", e.target.value)} />
                </Row>
                <Row label="Aspect ratio">
                  <input value={sVal("aspect_ratio")} placeholder="16 / 9" onChange={(e) => setStyle("aspect_ratio", e.target.value)} />
                </Row>
              </div>
            </Section>

            <Section title="Spacing (Box Model)" defaultOpen>
              <div className="rusto-box-model">
                <div className="rusto-bm-margin">
                  <span className="rusto-bm-label">MARGIN</span>
                  <input className="bm-t" placeholder="T" aria-label="Margin top" value={sVal("margin_top")} onChange={(e) => setStyle("margin_top", e.target.value)} />
                  <input className="bm-r" placeholder="R" aria-label="Margin right" value={sVal("margin_right")} onChange={(e) => setStyle("margin_right", e.target.value)} />
                  <input className="bm-b" placeholder="B" aria-label="Margin bottom" value={sVal("margin_bottom")} onChange={(e) => setStyle("margin_bottom", e.target.value)} />
                  <input className="bm-l" placeholder="L" aria-label="Margin left" value={sVal("margin_left")} onChange={(e) => setStyle("margin_left", e.target.value)} />
                  <div className="rusto-bm-padding">
                    <span className="rusto-bm-label">PADDING</span>
                    <input className="bm-t" placeholder="T" aria-label="Padding top" value={sVal("padding_top")} onChange={(e) => setStyle("padding_top", e.target.value)} />
                    <input className="bm-r" placeholder="R" aria-label="Padding right" value={sVal("padding_right")} onChange={(e) => setStyle("padding_right", e.target.value)} />
                    <input className="bm-b" placeholder="B" aria-label="Padding bottom" value={sVal("padding_bottom")} onChange={(e) => setStyle("padding_bottom", e.target.value)} />
                    <input className="bm-l" placeholder="L" aria-label="Padding left" value={sVal("padding_left")} onChange={(e) => setStyle("padding_left", e.target.value)} />
                    <div className="rusto-bm-core">Box</div>
                  </div>
                </div>
              </div>
              <div className="rusto-grid-2">
                <Row label="Padding shorthand">
                  <input
                    value={sVal("padding")}
                    placeholder="24px 16px"
                    onChange={(e) => setStyle("padding", e.target.value)}
                  />
                </Row>
                <Row label="Margin shorthand">
                  <input
                    value={sVal("margin")}
                    placeholder="0 auto"
                    onChange={(e) => setStyle("margin", e.target.value)}
                  />
                </Row>
              </div>
              <div className="rusto-chip-row">
                {["0", "12px", "24px", "48px 24px", "72px 24px"].map((p) => (
                  <button key={p} type="button" className="rusto-chip" onClick={() => setStyle("padding", p)}>
                    P: {p}
                  </button>
                ))}
              </div>
            </Section>

            <Section title="Typography">
              <div className="rusto-grid-2">
                <Row label="Size">
                  <input value={sVal("font_size")} placeholder="16px" onChange={(e) => setStyle("font_size", e.target.value)} />
                </Row>
                <Row label="Weight">
                  <select value={sVal("font_weight")} onChange={(e) => setStyle("font_weight", e.target.value)}>
                    <option value="">Default</option>
                    {["300", "400", "500", "600", "700", "800", "900"].map((w) => (
                      <option key={w} value={w}>{w}</option>
                    ))}
                  </select>
                </Row>
                <Row label="Line height">
                  <input value={sVal("line_height")} placeholder="1.4" onChange={(e) => setStyle("line_height", e.target.value)} />
                </Row>
                <Row label="Align">
                  <select value={sVal("text_align")} onChange={(e) => setStyle("text_align", e.target.value)}>
                    <option value="">Default</option>
                    <option value="left">Left</option>
                    <option value="center">Center</option>
                    <option value="right">Right</option>
                    <option value="justify">Justify</option>
                  </select>
                </Row>
                <Row label="Font family">
                  <select value={sVal("font_family")} onChange={(e) => setStyle("font_family", e.target.value)}>
                    <option value="">Sans (Default)</option>
                    <option value="sans">Sans</option>
                    <option value="mono">Monospace</option>
                    <option value="serif">Serif</option>
                  </select>
                </Row>
                <Row label="White space">
                  <select value={sVal("white_space")} onChange={(e) => setStyle("white_space", e.target.value)}>
                    <option value="">Normal</option>
                    <option value="nowrap">No Wrap</option>
                    <option value="pre-line">Pre Line</option>
                  </select>
                </Row>
              </div>
              <Row label="Text color">
                <div className="rusto-color-row">
                  <input
                    type="color"
                    value={sVal("color").startsWith("#") ? sVal("color") : "#0f172a"}
                    onChange={(e) => setStyle("color", e.target.value)}
                  />
                  <input value={sVal("color")} placeholder="#0f172a or var(--rusto-ink)" onChange={(e) => setStyle("color", e.target.value)} />
                </div>
              </Row>
              <div className="rusto-swatch-row">
                {Object.entries(doc.tokens || {})
                  .filter(([k]) => k !== "radius")
                  .map(([k, v]) => (
                    <button
                      key={k}
                      type="button"
                      className="rusto-swatch"
                      title={`Token: ${k} (${v})`}
                      style={{ background: v }}
                      onClick={() => setStyle("color", v)}
                    />
                  ))}
              </div>
            </Section>

            <Section title="Background & Surface">
              <Row label="Background color">
                <div className="rusto-color-row">
                  <input
                    type="color"
                    value={sVal("background").startsWith("#") ? sVal("background") : "#ffffff"}
                    onChange={(e) => setStyle("background", e.target.value)}
                  />
                  <input
                    value={sVal("background")}
                    placeholder="#ffffff / transparent"
                    onChange={(e) => setStyle("background", e.target.value)}
                  />
                </div>
              </Row>
              <Row label="Gradient preset">
                <select
                  value={sVal("background_gradient")}
                  onChange={(e) => setStyle("background_gradient", e.target.value)}
                >
                  {GRADIENT_PRESETS.map((g) => (
                    <option key={g.label} value={g.value}>
                      {g.label}
                    </option>
                  ))}
                </select>
              </Row>
              <Row label={`Opacity (${sVal("opacity") || "1"})`}>
                <input
                  type="range"
                  min="0"
                  max="1"
                  step="0.05"
                  value={sVal("opacity") || "1"}
                  onChange={(e) => setStyle("opacity", e.target.value)}
                />
              </Row>
            </Section>

            <Section title="Borders & Shadows">
              <div className="rusto-grid-2">
                <Row label="Radius">
                  <input value={sVal("border_radius")} placeholder="14px" onChange={(e) => setStyle("border_radius", e.target.value)} />
                </Row>
                <Row label="Border width">
                  <input value={sVal("border_width")} placeholder="1px" onChange={(e) => setStyle("border_width", e.target.value)} />
                </Row>
              </div>
              <Row label="Border color">
                <div className="rusto-color-row">
                  <input
                    type="color"
                    value={sVal("border_color").startsWith("#") ? sVal("border_color") : "#e2e8f0"}
                    onChange={(e) => setStyle("border_color", e.target.value)}
                  />
                  <input value={sVal("border_color")} placeholder="#e2e8f0" onChange={(e) => setStyle("border_color", e.target.value)} />
                </div>
              </Row>
              <Row label="Box shadow">
                <select value={sVal("box_shadow")} onChange={(e) => setStyle("box_shadow", e.target.value)}>
                  {SHADOW_PRESETS.map((sh) => (
                    <option key={sh.label} value={sh.value}>
                      {sh.label}
                    </option>
                  ))}
                </select>
              </Row>
            </Section>

            <Section title="Transform, Filters & Position">
              <div className="rusto-grid-2">
                <Row label="Scale">
                  <input value={sVal("transform_scale")} placeholder="1" onChange={(e) => setStyle("transform_scale", e.target.value)} />
                </Row>
                <Row label="Rotate (deg)">
                  <input value={sVal("transform_rotate")} placeholder="0" onChange={(e) => setStyle("transform_rotate", e.target.value)} />
                </Row>
                <Row label="Blur (px)">
                  <input value={sVal("filter_blur")} placeholder="0" onChange={(e) => setStyle("filter_blur", e.target.value)} />
                </Row>
                <Row label="Backdrop blur (px)">
                  <input value={sVal("backdrop_blur")} placeholder="0" onChange={(e) => setStyle("backdrop_blur", e.target.value)} />
                </Row>
                <Row label="Position">
                  <select value={sVal("position")} onChange={(e) => setStyle("position", e.target.value)}>
                    <option value="">Static</option>
                    <option value="relative">Relative</option>
                    <option value="absolute">Absolute</option>
                    <option value="sticky">Sticky</option>
                  </select>
                </Row>
                <Row label="Z-Index">
                  <input value={sVal("z_index")} placeholder="0" onChange={(e) => setStyle("z_index", e.target.value)} />
                </Row>
              </div>
            </Section>

            <Section title="Visibility & Custom CSS">
              <Row label={`Hide on ${bpLabel}`}>
                <select value={sVal("hide")} onChange={(e) => setStyle("hide", e.target.value)}>
                  <option value="">Visible</option>
                  <option value="yes">Hidden on {bpLabel}</option>
                </select>
              </Row>
              <Row label="Custom CSS declarations">
                <textarea
                  rows={3}
                  value={sVal("custom_css")}
                  placeholder="letter-spacing: -0.02em;"
                  onChange={(e) => setStyle("custom_css", e.target.value)}
                />
              </Row>
            </Section>
          </div>
        ) : null}

        {tab === "motion" ? (
          <div className="rusto-tab-pane">
            <button type="button" className="rusto-btn-primary rusto-full" onClick={onReplayMotion}>
              <Play size={14} /> Replay Animation Preview
            </button>

            <Row label="Animation Preset">
              <select
                value={node.motion?.preset || ""}
                onChange={(e) => onUpdateMotion(node.id, "preset", e.target.value)}
              >
                {MOTION_PRESETS.map((p) => (
                  <option key={p.id || "none"} value={p.id}>
                    {p.group === "None" ? p.label : `${p.group} · ${p.label}`}
                  </option>
                ))}
              </select>
            </Row>

            {node.motion?.preset === "custom" ? (
              <div className="rusto-kf-panel">
                <div className="rusto-kf-head">Custom Keyframe (From → To)</div>
                <div className="rusto-grid-2">
                  <Row label="From Opacity">
                    <input
                      type="number"
                      min="0"
                      max="1"
                      step="0.1"
                      value={node.motion?.custom?.from_opacity ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_opacity", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="To Opacity">
                    <input
                      type="number"
                      min="0"
                      max="1"
                      step="0.1"
                      value={node.motion?.custom?.to_opacity ?? 1}
                      onChange={(e) => onUpdateCustomKf(node.id, "to_opacity", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="From Y (px)">
                    <input
                      type="number"
                      value={node.motion?.custom?.from_y ?? 28}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_y", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="To Y (px)">
                    <input
                      type="number"
                      value={node.motion?.custom?.to_y ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "to_y", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="From X (px)">
                    <input
                      type="number"
                      value={node.motion?.custom?.from_x ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_x", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="To X (px)">
                    <input
                      type="number"
                      value={node.motion?.custom?.to_x ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "to_x", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="From Scale">
                    <input
                      type="number"
                      min="0.1"
                      max="3"
                      step="0.05"
                      value={node.motion?.custom?.from_scale ?? 0.92}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_scale", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="To Scale">
                    <input
                      type="number"
                      min="0.1"
                      max="3"
                      step="0.05"
                      value={node.motion?.custom?.to_scale ?? 1}
                      onChange={(e) => onUpdateCustomKf(node.id, "to_scale", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="From Rotate (deg)">
                    <input
                      type="number"
                      value={node.motion?.custom?.from_rotate ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_rotate", Number(e.target.value))}
                    />
                  </Row>
                  <Row label="From Blur (px)">
                    <input
                      type="number"
                      min="0"
                      max="40"
                      value={node.motion?.custom?.from_blur ?? 0}
                      onChange={(e) => onUpdateCustomKf(node.id, "from_blur", Number(e.target.value))}
                    />
                  </Row>
                </div>
              </div>
            ) : null}

            <Row label="Trigger">
              <select
                value={node.motion?.trigger || "load"}
                onChange={(e) => onUpdateMotion(node.id, "trigger", e.target.value)}
              >
                <option value="load">On Page Load</option>
                <option value="scroll">Scroll Reveal (enters viewport)</option>
                <option value="parallax">Scroll Parallax</option>
                <option value="loop">Continuous Loop</option>
              </select>
            </Row>

            <Row label={`Duration (${node.motion?.duration_ms || 550} ms)`}>
              <input
                type="range"
                min="150"
                max="3000"
                step="50"
                value={node.motion?.duration_ms || 550}
                onChange={(e) => onUpdateMotion(node.id, "duration_ms", Number(e.target.value))}
              />
            </Row>

            <Row label={`Delay (${node.motion?.delay_ms || 0} ms)`}>
              <input
                type="range"
                min="0"
                max="2000"
                step="50"
                value={node.motion?.delay_ms || 0}
                onChange={(e) => onUpdateMotion(node.id, "delay_ms", Number(e.target.value))}
              />
            </Row>

            <div className="rusto-grid-2">
              <Row label="Easing Curve">
                <select
                  value={node.motion?.easing || ""}
                  onChange={(e) => onUpdateMotion(node.id, "easing", e.target.value)}
                >
                  {EASINGS.map((e) => (
                    <option key={e.id || "def"} value={e.id}>
                      {e.label}
                    </option>
                  ))}
                </select>
              </Row>
              <Row label="Repeat">
                <select
                  value={node.motion?.repeat || ""}
                  onChange={(e) => onUpdateMotion(node.id, "repeat", e.target.value)}
                >
                  <option value="">Once</option>
                  <option value="2">2x</option>
                  <option value="3">3x</option>
                  <option value="infinite">Infinite</option>
                </select>
              </Row>
            </div>

            {node.motion?.trigger === "parallax" ? (
              <Row label={`Parallax Speed (${node.motion?.parallax_speed || 0})`}>
                <input
                  type="range"
                  min="-40"
                  max="40"
                  step="2"
                  value={node.motion?.parallax_speed || 0}
                  onChange={(e) => onUpdateMotion(node.id, "parallax_speed", Number(e.target.value))}
                />
              </Row>
            ) : null}

            <Row label="Hover Micro-Interaction">
              <select
                value={node.motion?.hover_effect || ""}
                onChange={(e) => onUpdateMotion(node.id, "hover_effect", e.target.value)}
              >
                {HOVER_EFFECTS.map((h) => (
                  <option key={h.id || "none"} value={h.id}>
                    {h.label}
                  </option>
                ))}
              </select>
            </Row>
          </div>
        ) : null}
      </div>
    </aside>
  );
}
