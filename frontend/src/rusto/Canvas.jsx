import React, { useEffect, useRef, useState } from "react";
import { ArrowDown, ArrowUp, Copy, Lock, Plus, Trash2 } from "lucide-react";
import {
  canAcceptChildren,
  nodeLabel,
  resolveEffectiveStyle,
  splitWidgetStyle,
  styleToCssObject,
} from "./schema.js";

function LucideSvg({ name, size = 18, iconMap }) {
  const svgInner = iconMap?.[name] || iconMap?.sparkles || '<circle cx="12" cy="12" r="5" />';
  return (
    <svg
      className="ve-lucide"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: svgInner }}
    />
  );
}

function InlineText({ value, onCommit, tag = "span", className = "" }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(value);

  if (editing) {
    return (
      <input
        className="rusto-inline-input"
        value={draft}
        autoFocus
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => {
          setEditing(false);
          if (draft !== value) onCommit(draft);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            setEditing(false);
            if (draft !== value) onCommit(draft);
          } else if (e.key === "Escape") {
            setEditing(false);
            setDraft(value);
          }
        }}
      />
    );
  }

  const Tag = tag;
  return (
    <Tag
      className={className}
      title="Double-click to edit text"
      onDoubleClick={(e) => {
        e.stopPropagation();
        setDraft(value);
        setEditing(true);
      }}
    >
      {value || "Double-click to edit"}
    </Tag>
  );
}

function WidgetView({ node, innerStyle, iconMap, onQuickText, onQuickBody }) {
  const s = node.settings || {};
  if (s.global_id) {
    return (
      <div className="rusto-global-pill">
        <span className="rusto-widget-chip">Global #{s.global_id}</span>
        <span>{node.name || "Synced Global Component"}</span>
      </div>
    );
  }
  const text = s.text || "";
  const body = s.body || "";

  switch (node.widget) {
    case "heading": {
      const tag = ["h1", "h2", "h3", "h4", "h5", "h6"].includes(s.tag) ? s.tag : "h2";
      return <InlineText tag={tag} value={text || "Heading"} onCommit={onQuickText} className="rusto-w-heading" />;
    }
    case "text":
    case "read-more":
      return (
        <div className="ve-text">
          <InlineText tag="p" value={text || "Paragraph text"} onCommit={onQuickText} />
        </div>
      );
    case "icon":
      return (
        <span className="ve-icon-box" style={innerStyle}>
          <LucideSvg name={s.icon || "sparkles"} size={Number(s.size || 18)} iconMap={iconMap} />
        </span>
      );
    case "badge":
      return (
        <span className="ve-badge" style={innerStyle}>
          <InlineText value={text || "Badge"} onCommit={onQuickText} />
        </span>
      );
    case "button": {
      const variant = ["secondary", "outline", "ghost", "white"].includes(s.variant) ? s.variant : "primary";
      const showLabel = Boolean(text) || !s.icon;
      return (
        <span className={`ve-button ve-btn-${variant}`} style={innerStyle}>
          {s.icon ? <LucideSvg name={s.icon} size={16} iconMap={iconMap} /> : null}
          {showLabel ? <InlineText value={text || "Button"} onCommit={onQuickText} /> : null}
        </span>
      );
    }
    case "sparkline": {
      const vals = (s.items || "4,6,3,10,5,8,4,12,6,14")
        .split(/[,\s]+/)
        .map((n) => Number(n))
        .filter((n) => Number.isFinite(n) && n >= 0);
      const maxV = Math.max(1, ...vals);
      const accent = s.accent || "#3e4fd4";
      return (
        <div className="ve-sparkline">
          <div className="ve-spark-bars">
            {vals.map((v, i) => (
              <span
                key={i}
                className="ve-spark-bar"
                style={{
                  height: `${Math.max(3, Math.round((v / maxV) * 16))}px`,
                  background: v * 10 >= maxV * 6 ? accent : "#e4e6ee",
                }}
              />
            ))}
          </div>
          {s.label ? <span className="ve-spark-label">{s.label}</span> : null}
        </div>
      );
    }
    case "timeline": {
      const rows = (s.items || "#10b981|9:02 AM|Co-founder ran 3 times via MCP")
        .split("\n")
        .filter((l) => l.trim());
      return (
        <ul className="ve-timeline">
          {rows.map((line, i) => {
            const parts = line.split("|");
            const dot = parts.length >= 3 ? parts[0].trim() : "#3e4fd4";
            const time = parts.length >= 3 ? parts[1].trim() : parts.length === 2 ? parts[0].trim() : "";
            const msg = parts.length >= 3 ? parts.slice(2).join("|").trim() : parts[parts.length - 1].trim();
            return (
              <li key={i} className="ve-tl-item">
                <span className="ve-tl-rail">
                  <span className="ve-tl-dot" style={{ background: dot }} />
                </span>
                <div className="ve-tl-body">
                  <span className="ve-tl-time">{time}</span>
                  <span className="ve-tl-msg">{msg}</span>
                </div>
              </li>
            );
          })}
        </ul>
      );
    }
    case "avatar": {
      const initials = (s.initials || (text[0] || "U").toUpperCase()).slice(0, 2);
      return (
        <div className="ve-avatar-row">
          <span className="ve-avatar-circle" style={{ background: s.bg || "#eef0fc", color: s.color || "#3e4fd4" }}>
            {initials}
          </span>
          <div className="ve-avatar-meta">
            <strong>{text || "User"}</strong>
            {body ? <span className="ve-avatar-sub">{body}</span> : null}
          </div>
        </div>
      );
    }
    case "filter-chips": {
      const items = (s.items || "All, Published, Draft, Archived")
        .split(/[,\n]+/)
        .map((x) => x.trim())
        .filter(Boolean);
      return (
        <div className="ve-filter-chips" data-variant={s.variant === "pills" ? "pills" : undefined}>
          {items.map((item, idx) => (
            <span key={idx} className={`ve-filter-chip ${idx === 0 ? "is-active" : ""}`}>
              {item}
            </span>
          ))}
        </div>
      );
    }
    case "image":
    case "featured-image":
    case "site-logo":
      return s.src ? (
        <img src={s.src} alt={s.alt || ""} className="rusto-w-img" />
      ) : (
        <div className="rusto-img-placeholder">Image — select from Media Picker in Inspector</div>
      );
    case "card":
      return (
        <div className="ve-card">
          {s.src ? <img src={s.src} alt={text} /> : null}
          <h3>
            <InlineText value={text || "Card Title"} onCommit={onQuickText} />
          </h3>
          {body ? <InlineText tag="p" value={body} onCommit={onQuickBody} /> : null}
          {s.label ? <span className="ve-button">{s.label}</span> : null}
        </div>
      );
    case "app-bar":
      return (
        <header className="ve-app-bar">
          <strong>
            <InlineText value={text || "App"} onCommit={onQuickText} />
          </strong>
          {s.label ? <span className="ve-app-bar-action">{s.label}</span> : null}
        </header>
      );
    case "bottom-nav": {
      const items = (s.items || "Home|/\nExplore|/explore\nSaved|/saved\nProfile|/profile")
        .split("\n")
        .filter((l) => l.trim())
        .map((l, idx) => {
          const parts = l.split("|");
          const label = (parts[0] || "").trim();
          const icon = (parts[2] || "").trim();
          const flag = (parts[3] || "").trim();
          const active = flag === "1" || flag === "true" || (!flag && idx === 0);
          return { label, icon, active };
        });
      return (
        <nav className="ve-bottom-nav" style={innerStyle}>
          {items.map((it, idx) => (
            <span key={idx} className={it.active ? "is-active rusto-tab-active" : ""}>
              {it.icon ? <LucideSvg name={it.icon} size={22} iconMap={iconMap} /> : null}
              {it.label ? <span>{it.label}</span> : null}
            </span>
          ))}
        </nav>
      );
    }
    case "input":
      return (
        <div className="ve-input-field">
          {text.trim() ? <span className="ve-input-label">{text}</span> : null}
          <span className="ve-input-wrap" style={innerStyle}>
            {s.icon ? (
              <span className="ve-input-icon">
                <LucideSvg name={s.icon} size={14} iconMap={iconMap} />
              </span>
            ) : null}
            <input type="text" readOnly placeholder={body || "Enter value…"} />
            {s.kbd ? <kbd className="ve-input-kbd">{s.kbd}</kbd> : null}
          </span>
        </div>
      );
    case "switch":
      return (
        <div className="ve-switch-field">
          <span>{text || "Enable option"}</span>
          <input type="checkbox" defaultChecked readOnly />
        </div>
      );
    case "icon-box":
      return (
        <div className="ve-box">
          <span className="ve-icon">{s.icon === "check" ? "✓" : s.icon === "heart" ? "♥" : "★"}</span>
          <strong>
            <InlineText value={text || "Icon Box"} onCommit={onQuickText} />
          </strong>
          <p>{body || "Supporting description."}</p>
        </div>
      );
    case "price-table":
      return (
        <div className="ve-price">
          <h3>{text || "Plan"}</h3>
          <p className="ve-price-value">{s.price || "$29/mo"}</p>
          <p className="rusto-pre">{body || "Feature 1\nFeature 2"}</p>
          <span className="ve-button">{s.label || "Choose"}</span>
        </div>
      );
    case "cta":
      return (
        <div className="ve-cta">
          <h3>{text || "Call to Action"}</h3>
          <p>{body || "Encourage visitors to take action."}</p>
          <span className="ve-button">{s.label || "Get Started"}</span>
        </div>
      );
    case "alert":
      return (
        <div className="ve-alert">
          <strong>{text || "Notice"}</strong>
          <p>{body || "Alert details."}</p>
        </div>
      );
    case "progress": {
      const val = Math.min(100, Math.max(0, Number(s.number || 70)));
      const fill = s.fill_color || "var(--rusto-primary, #3e4fd4)";
      const track = s.track_color || "#e1e3ee";
      return (
        <div className="ve-progress">
          {text || s.label_right ? (
            <div className="ve-progress-head">
              <span>{text}</span>
              <span>{s.label_right || ""}</span>
            </div>
          ) : null}
          <div className="ve-progress-track" style={{ background: track }}>
            <div className="ve-progress-fill" style={{ width: `${val}%`, background: fill }} />
          </div>
          {body ? <span className="ve-progress-sub">{body}</span> : null}
        </div>
      );
    }
    case "counter":
      return (
        <p className="ve-counter">
          <strong>{s.number || 100}</strong> <span>{text || "Metric"}</span>
        </p>
      );
    case "rating": {
      const count = Math.min(5, Math.max(0, Number(s.number || 5)));
      return <p className="ve-rating">{"★".repeat(count)}</p>;
    }
    case "divider":
      return <hr />;
    case "spacer":
      return <div className="rusto-spacer" style={{ height: `${Number(s.size || 32)}px` }}>Spacer ({s.size || 32}px)</div>;
    case "blockquote":
      return (
        <blockquote>
          <p>{text || "Quote text"}</p>
        </blockquote>
      );
    case "form": {
      const fields = (s.items || "text|Name|name\nemail|Email|email").split("\n").filter(Boolean);
      return (
        <div className="ve-form">
          {fields.map((line, i) => {
            const [, label] = line.split("|");
            return (
              <div key={i} className="ve-input-field">
                <span>{label || "Field"}</span>
                <input type="text" readOnly placeholder={label || ""} />
              </div>
            );
          })}
          <span className="ve-button">Send</span>
        </div>
      );
    }
    default:
      return (
        <div className="rusto-generic-widget">
          <span className="rusto-widget-chip">{node.widget}</span>
          <span>{text || nodeLabel(node)}</span>
        </div>
      );
  }
}

function CanvasNode({
  node,
  selectedId,
  device,
  activeState,
  animTick,
  dragOverId,
  iconMap,
  onSelect,
  onQuickText,
  onQuickBody,
  onAction,
  onContextMenuNode,
  onDragStartNode,
  onDragOverNode,
  onDropNode,
}) {
  const nodeRef = useRef(null);
  const isSelected = selectedId === node.id;
  const effStyle = resolveEffectiveStyle(node, device, activeState);
  const isHidden = effStyle.hide === "yes";
  const { outer: outerMap, inner: innerMap } =
    node.kind === "widget" ? splitWidgetStyle(node.widget, effStyle) : { outer: effStyle, inner: {} };
  const inlineStyle = styleToCssObject(outerMap, node.motion);
  const innerStyle = styleToCssObject(innerMap);
  if (node.kind === "column") {
    const w = Number(node.settings?.width || 100);
    inlineStyle.flex = device === "mobile" ? "1 1 100%" : `1 1 ${Math.max(10, Math.min(100, w))}%`;
  }

  const preset = node.motion?.preset || effStyle.motion || "";
  const hoverFx = node.motion?.hover_effect || "";
  const motionClasses = [
    preset && preset !== "custom" ? `ve-motion-${preset}` : "",
    hoverFx ? `ru-hover-${hoverFx}` : "",
  ]
    .filter(Boolean)
    .join(" ");

  useEffect(() => {
    const el = nodeRef.current;
    if (!el || preset !== "custom" || !node.motion?.custom || typeof el.animate !== "function") {
      return;
    }
    const kf = node.motion.custom;
    const fromFrame = {
      opacity: kf.from_opacity ?? 0,
      transform: `translate3d(${kf.from_x || 0}px, ${kf.from_y || 0}px, 0) scale(${kf.from_scale ?? 1}) rotate(${kf.from_rotate || 0}deg)`,
      filter: kf.from_blur ? `blur(${kf.from_blur}px)` : "blur(0px)",
    };
    const toFrame = {
      opacity: kf.to_opacity ?? 1,
      transform: `translate3d(${kf.to_x || 0}px, ${kf.to_y || 0}px, 0) scale(${kf.to_scale ?? 1}) rotate(${kf.to_rotate || 0}deg)`,
      filter: kf.to_blur ? `blur(${kf.to_blur}px)` : "blur(0px)",
    };
    const curves = {
      spring: "cubic-bezier(0.22, 1.32, 0.36, 1)",
      bounce: "cubic-bezier(0.34, 1.56, 0.64, 1)",
      snappy: "cubic-bezier(0.16, 1, 0.3, 1)",
    };
    const anim = el.animate([fromFrame, toFrame], {
      duration: node.motion.duration_ms || 600,
      delay: node.motion.delay_ms || 0,
      easing: curves[node.motion.easing] || node.motion.easing || "cubic-bezier(0.16, 1, 0.3, 1)",
      iterations: node.motion.repeat === "infinite" ? Infinity : Number(node.motion.repeat || 1),
      fill: "both",
    });
    return () => anim.cancel();
  }, [preset, node.motion, animTick]);

  const wrapperClass = [
    "rusto-node",
    `rusto-kind-${node.kind}`,
    isSelected ? "is-selected" : "",
    isHidden ? "is-hidden-bp" : "",
    dragOverId === node.id ? "is-drop-target" : "",
    motionClasses,
  ]
    .filter(Boolean)
    .join(" ");

  const handleDragStart = (e) => {
    e.stopPropagation();
    e.dataTransfer.setData("application/x-rusto-node", node.id);
    e.dataTransfer.effectAllowed = "move";
    onDragStartNode(node.id);
  };

  const handleDragOver = (e) => {
    e.preventDefault();
    e.stopPropagation();
    onDragOverNode(node.id);
  };

  const handleDrop = (e) => {
    e.preventDefault();
    e.stopPropagation();
    const widget = e.dataTransfer.getData("application/x-rusto-widget");
    const draggedNodeId = e.dataTransfer.getData("application/x-rusto-node");
    onDropNode({ targetId: node.id, widget, draggedNodeId });
  };

  const handleContextMenu = (e) => {
    e.preventDefault();
    e.stopPropagation();
    onSelect(node.id);
    onContextMenuNode({ nodeId: node.id, x: e.clientX, y: e.clientY });
  };

  const toolbar = isSelected ? (
    <div className="rusto-node-bar" onClick={(e) => e.stopPropagation()}>
      <span className="rusto-node-tag">
        {node.locked ? <Lock size={11} /> : null}
        {nodeLabel(node)}
      </span>
      <button type="button" title="Move up" onClick={() => onAction("up", node.id)}>
        <ArrowUp size={12} />
      </button>
      <button type="button" title="Move down" onClick={() => onAction("down", node.id)}>
        <ArrowDown size={12} />
      </button>
      <button type="button" title="Duplicate (Ctrl+D)" onClick={() => onAction("duplicate", node.id)}>
        <Copy size={12} />
      </button>
      {canAcceptChildren(node) ? (
        <button type="button" title="Add text inside" onClick={() => onAction("add-child", node.id)}>
          <Plus size={12} />
        </button>
      ) : null}
      <button type="button" className="danger" title="Delete" onClick={() => onAction("delete", node.id)}>
        <Trash2 size={12} />
      </button>
    </div>
  ) : null;

  const renderChildren = () =>
    node.children.length > 0 ? (
      node.children.map((child) => (
        <CanvasNode
          key={`${child.id}-${animTick}`}
          node={child}
          selectedId={selectedId}
          device={device}
          activeState={activeState}
          animTick={animTick}
          dragOverId={dragOverId}
          iconMap={iconMap}
          onSelect={onSelect}
          onQuickText={onQuickText}
          onQuickBody={onQuickBody}
          onAction={onAction}
          onContextMenuNode={onContextMenuNode}
          onDragStartNode={onDragStartNode}
          onDragOverNode={onDragOverNode}
          onDropNode={onDropNode}
        />
      ))
    ) : (
      <div className="rusto-empty-slot">Drop widget here or click from Elements</div>
    );

  if (node.kind === "section") {
    return (
      <section
        ref={nodeRef}
        className={wrapperClass}
        style={inlineStyle}
        draggable={!node.locked}
        onDragStart={handleDragStart}
        onDragOver={handleDragOver}
        onDrop={handleDrop}
        onContextMenu={handleContextMenu}
        onClick={(e) => {
          e.stopPropagation();
          onSelect(node.id);
        }}
      >
        {toolbar}
        <div className="ve-row">{renderChildren()}</div>
      </section>
    );
  }

  if (node.kind === "container" || node.kind === "column") {
    const role = node.settings?.role || "";
    const collection = node.settings?.collection || "";
    return (
      <div
        ref={nodeRef}
        className={`${wrapperClass} ${node.kind === "container" ? "ve-container" : "ve-column"}`}
        style={inlineStyle}
        draggable={!node.locked}
        onDragStart={handleDragStart}
        onDragOver={handleDragOver}
        onDrop={handleDrop}
        onContextMenu={handleContextMenu}
        onClick={(e) => {
          e.stopPropagation();
          onSelect(node.id);
        }}
      >
        {toolbar}
        {role || collection ? (
          <div className="rusto-global-pill">
            {role ? <span className="rusto-widget-chip">{role} · #{node.id}</span> : null}
            {collection ? <span className="rusto-widget-chip">CMS Loop: {collection}</span> : null}
          </div>
        ) : null}
        {renderChildren()}
      </div>
    );
  }

  return (
    <div
      ref={nodeRef}
      className={`${wrapperClass} ve-widget`}
      data-widget={node.widget}
      style={inlineStyle}
      draggable={!node.locked}
      onDragStart={handleDragStart}
      onDragOver={handleDragOver}
      onDrop={handleDrop}
      onContextMenu={handleContextMenu}
      onClick={(e) => {
        e.stopPropagation();
        onSelect(node.id);
      }}
    >
      {toolbar}
      <WidgetView
        node={node}
        innerStyle={innerStyle}
        iconMap={iconMap}
        onQuickText={(val) => onQuickText(node.id, val)}
        onQuickBody={(val) => onQuickBody(node.id, val)}
      />
    </div>
  );
}

export function Canvas({
  doc,
  selectedId,
  device,
  customWidth,
  activeState,
  zoom,
  animTick,
  iconMap,
  onSelect,
  onSetState,
  onQuickText,
  onQuickBody,
  onAction,
  onContextMenuNode,
  onDropNode,
}) {
  const [dragOverId, setDragOverId] = useState("");
  const isPhoneFrame = (doc.mode === "mobile" && device !== "tablet" && device !== "custom") || device === "mobile";
  const frameWidth =
    device === "desktop"
      ? doc.mode === "mobile"
        ? "390px"
        : "100%"
      : device === "tablet"
        ? "768px"
        : device === "mobile"
          ? "390px"
          : `${customWidth}px`;

  const tokenStyle = {};
  for (const [k, v] of Object.entries(doc.tokens || {})) {
    if (v) tokenStyle[`--rusto-${k.replace(/_/g, "-")}`] = v;
  }
  if (doc.settings?.background) {
    tokenStyle.background = doc.settings.background;
  }

  const handleRootDrop = (e) => {
    e.preventDefault();
    setDragOverId("");
    const widget = e.dataTransfer.getData("application/x-rusto-widget");
    const draggedNodeId = e.dataTransfer.getData("application/x-rusto-node");
    onDropNode({ targetId: "__root__", widget, draggedNodeId });
  };

  return (
    <div
      className="rusto-stage"
      onClick={() => onSelect("")}
      onDragLeave={() => setDragOverId("")}
    >
      {activeState !== "normal" ? (
        <div className="rusto-state-banner" onClick={(e) => e.stopPropagation()}>
          <span>Editing &amp; previewing <code>:{activeState}</code> state</span>
          <button type="button" onClick={() => onSetState("normal")}>
            Back to normal
          </button>
        </div>
      ) : null}
      <div
        className={`rusto-viewport ${isPhoneFrame ? "is-phone" : ""}`}
        style={{
          width: frameWidth,
          zoom: zoom !== 100 ? `${zoom}%` : undefined,
        }}
        onDragOver={(e) => e.preventDefault()}
        onDrop={handleRootDrop}
      >
        {isPhoneFrame ? (
          <div className="rusto-phone-status" aria-hidden="true">
            <span>9:41</span>
            <span className="rusto-phone-notch" />
            <span>5G 100%</span>
          </div>
        ) : null}
        <div className="ve-doc rusto-canvas-doc" style={tokenStyle}>
          {doc.elements.length === 0 ? (
            <div className="rusto-empty-canvas">
              <p>Your canvas is empty.</p>
              <p className="rusto-muted">Drag any widget from the left panel or pick a Web / Mobile Starter Template.</p>
            </div>
          ) : (
            doc.elements.map((node) => (
              <CanvasNode
                key={`${node.id}-${animTick}`}
                node={node}
                selectedId={selectedId}
                device={device}
                activeState={activeState}
                animTick={animTick}
                dragOverId={dragOverId}
                iconMap={iconMap}
                onSelect={onSelect}
                onQuickText={onQuickText}
                onQuickBody={onQuickBody}
                onAction={onAction}
                onContextMenuNode={onContextMenuNode}
                onDragStartNode={() => {}}
                onDragOverNode={setDragOverId}
                onDropNode={(info) => {
                  setDragOverId("");
                  onDropNode(info);
                }}
              />
            ))
          )}
        </div>
        {isPhoneFrame ? <div className="rusto-phone-home" aria-hidden="true" /> : null}
      </div>
    </div>
  );
}
