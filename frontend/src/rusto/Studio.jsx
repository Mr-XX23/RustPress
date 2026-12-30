import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  Blocks,
  Code2,
  Copy,
  Database,
  Download,
  ExternalLink,
  Layers,
  LayoutGrid,
  Monitor,
  Palette,
  PanelLeft,
  PanelRight,
  Play,
  Plus,
  Redo2,
  Save,
  Smartphone,
  Sparkles,
  Tablet,
  Trash2,
  Undo2,
  Upload,
  X,
} from "lucide-react";
import { Canvas } from "./Canvas.jsx";
import { Inspector } from "./Inspector.jsx";
import {
  canAcceptChildren,
  cloneWithFreshIds,
  findNode,
  findParentList,
  isDescendant,
  makeContainer,
  makeSection,
  makeWidget,
  nodeLabel,
  normalizeDoc,
} from "./schema.js";

function LayerTree({ nodes, depth = 0, selectedId, onSelect, onAction }) {
  return nodes.map((node) => (
    <div key={node.id}>
      <div
        className={`rusto-layer-row ${selectedId === node.id ? "is-selected" : ""}`}
        style={{ paddingLeft: `${10 + depth * 14}px` }}
        onClick={() => onSelect(node.id)}
      >
        <span className="rusto-layer-dot" data-kind={node.kind} />
        <span className="rusto-layer-name">{nodeLabel(node)}</span>
        <span className="rusto-layer-actions" onClick={(e) => e.stopPropagation()}>
          <button type="button" title="Duplicate" onClick={() => onAction("duplicate", node.id)}>
            <Copy size={11} />
          </button>
          <button type="button" title="Delete" onClick={() => onAction("delete", node.id)}>
            <Trash2 size={11} />
          </button>
        </span>
      </div>
      {node.children?.length > 0 ? (
        <LayerTree
          nodes={node.children}
          depth={depth + 1}
          selectedId={selectedId}
          onSelect={onSelect}
          onAction={onAction}
        />
      ) : null}
    </div>
  ));
}

export function Studio({ config }) {
  const [doc, setDoc] = useState(() => normalizeDoc({ version: 1, mode: "web", elements: [] }));
  const [loaded, setLoaded] = useState(false);
  const [selectedId, setSelectedId] = useState("");
  const [leftTab, setLeftTab] = useState("elements");
  const [search, setSearch] = useState("");
  const [device, setDevice] = useState("desktop");
  const [customWidth, setCustomWidth] = useState(1120);
  const [activeState, setActiveState] = useState("normal");
  const [zoom, setZoom] = useState(100);
  const [animTick, setAnimTick] = useState(0);
  const [undoStack, setUndoStack] = useState([]);
  const [redoStack, setRedoStack] = useState([]);
  const [status, setStatus] = useState("Loading…");
  const [dirty, setDirty] = useState(false);

  // Modals
  const [exportOpen, setExportOpen] = useState(false);
  const [exportFormat, setExportFormat] = useState("react-native");
  const [exportCode, setExportCode] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  const [mediaOpen, setMediaOpen] = useState(false);
  const [mediaItems, setMediaItems] = useState([]);
  const [mediaCallback, setMediaCallback] = useState(null);

  const [templateName, setTemplateName] = useState("");
  const [savedTemplates, setSavedTemplates] = useState(() => config.savedTemplates || []);
  const [styleClipboard, setStyleClipboard] = useState(null);
  const [cmsPreview, setCmsPreview] = useState({ collections: {}, activeItem: null });
  const [livePreview, setLivePreview] = useState(true);
  const [ctxMenu, setCtxMenu] = useState(null);
  const [showLeft, setShowLeft] = useState(true);
  const [showRight, setShowRight] = useState(true);
  const [importDraft, setImportDraft] = useState("");
  const [importError, setImportError] = useState("");

  const iconMap = useMemo(() => {
    const m = {};
    for (const ic of config.icons || []) m[ic.id] = ic.svg;
    return m;
  }, [config.icons]);

  const docUrl = config.docUrl || `/admin/visual/${config.postId}/document`;
  const exportUrl = config.exportUrl !== undefined ? config.exportUrl : `/admin/visual/${config.postId}/export`;
  const previewDataUrl = config.previewDataUrl || "/admin/visual/preview-data";

  useEffect(() => {
    fetch(previewDataUrl)
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => {
        if (data && data.collections) {
          setCmsPreview({
            collections: data.collections || {},
            activeItem: data.activeItem || null,
          });
        }
      })
      .catch(() => {});
  }, [previewDataUrl]);

  useEffect(() => {
    fetch(docUrl)
      .then((r) => r.json())
      .then((data) => {
        const normalized = normalizeDoc(data.document);
        setDoc(normalized);
        if (normalized.mode === "mobile") setDevice("mobile");
        setLoaded(true);
        setStatus("Ready");
      })
      .catch(() => {
        setStatus("Failed to load document");
        setLoaded(true);
      });
  }, [docUrl]);

  const mutateDoc = useCallback((mutator, recordHistory = true) => {
    setDoc((prev) => {
      if (recordHistory) {
        setUndoStack((u) => [...u.slice(-39), JSON.stringify(prev)]);
        setRedoStack([]);
      }
      const next = structuredClone(prev);
      mutator(next);
      return next;
    });
    setDirty(true);
  }, []);

  const savingRef = React.useRef(false);
  const handleSave = useCallback(async () => {
    if (savingRef.current) return;
    savingRef.current = true;
    setStatus("Saving…");
    try {
      const resp = await fetch(docUrl, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ csrf_token: config.csrf, document: doc }),
      });
      if (resp.ok) {
        setDirty(false);
        setStatus("Saved");
      } else {
        setStatus(await resp.text());
      }
    } catch {
      setStatus("Save failed");
    } finally {
      savingRef.current = false;
    }
  }, [config.postId, config.csrf, doc]);

  const handleUndo = useCallback(() => {
    setUndoStack((u) => {
      if (!u.length) return u;
      const last = u[u.length - 1];
      setRedoStack((r) => [...r, JSON.stringify(doc)]);
      setDoc(normalizeDoc(JSON.parse(last)));
      setDirty(true);
      return u.slice(0, -1);
    });
  }, [doc]);

  const handleRedo = useCallback(() => {
    setRedoStack((r) => {
      if (!r.length) return r;
      const last = r[r.length - 1];
      setUndoStack((u) => [...u, JSON.stringify(doc)]);
      setDoc(normalizeDoc(JSON.parse(last)));
      setDirty(true);
      return r.slice(0, -1);
    });
  }, [doc]);

  const addWidget = useCallback(
    (widgetId) => {
      const created = makeWidget(widgetId);
      mutateDoc((draft) => {
        const selected = selectedId ? findNode(draft.elements, selectedId) : null;
        if (selected && canAcceptChildren(selected)) {
          selected.children.push(created);
        } else if (selected) {
          const loc = findParentList(draft.elements, selected.id);
          if (loc) loc.list.splice(loc.index + 1, 0, created);
          else draft.elements.push(created);
        } else if (draft.mode === "mobile") {
          draft.elements.push(created);
        } else {
          // Put into last column or container, or create a section
          let target = null;
          const walk = (arr) => {
            for (const n of arr) {
              if (n.kind === "column" || n.kind === "container") target = n;
              walk(n.children || []);
            }
          };
          walk(draft.elements);
          if (!target) {
            const sec = makeSection(1);
            draft.elements.push(sec);
            target = sec.children[0];
          }
          target.children.push(created);
        }
      });
      setSelectedId(created.id);
    },
    [mutateDoc, selectedId],
  );

  const handleNodeAction = useCallback(
    (action, id) => {
      if (action === "delete") {
        mutateDoc((draft) => {
          const loc = findParentList(draft.elements, id);
          if (loc) loc.list.splice(loc.index, 1);
        });
        if (selectedId === id) setSelectedId("");
      } else if (action === "duplicate") {
        let newId = "";
        mutateDoc((draft) => {
          const loc = findParentList(draft.elements, id);
          if (!loc) return;
          const copy = cloneWithFreshIds(loc.list[loc.index]);
          newId = copy.id;
          loc.list.splice(loc.index + 1, 0, copy);
        });
        if (newId) setSelectedId(newId);
      } else if (action === "up" || action === "down") {
        mutateDoc((draft) => {
          const loc = findParentList(draft.elements, id);
          if (!loc) return;
          const to = action === "up" ? loc.index - 1 : loc.index + 1;
          if (to < 0 || to >= loc.list.length) return;
          const [moved] = loc.list.splice(loc.index, 1);
          loc.list.splice(to, 0, moved);
        });
      } else if (action === "add-child") {
        const child = makeWidget("text");
        mutateDoc((draft) => {
          const target = findNode(draft.elements, id);
          if (target && canAcceptChildren(target)) {
            target.children.push(child);
          }
        });
        setSelectedId(child.id);
      } else if (action === "wrap-flex") {
        let wrapId = "";
        mutateDoc((draft) => {
          const loc = findParentList(draft.elements, id);
          if (!loc) return;
          const wrapper = makeContainer("flex");
          wrapId = wrapper.id;
          wrapper.children.push(loc.list[loc.index]);
          loc.list.splice(loc.index, 1, wrapper);
        });
        if (wrapId) setSelectedId(wrapId);
      } else if (action === "toggle-lock") {
        mutateDoc((draft) => {
          const target = findNode(draft.elements, id);
          if (target) target.locked = !target.locked;
        });
      }
    },
    [mutateDoc, selectedId],
  );

  const handleCopyStyle = useCallback(
    (id) => {
      const target = findNode(doc.elements, id);
      if (!target) return;
      setStyleClipboard(
        structuredClone({
          style: target.style,
          states: target.states,
          motion: target.motion,
        }),
      );
      setStatus("Style copied");
    },
    [doc],
  );

  const handlePasteStyle = useCallback(
    (id) => {
      if (!styleClipboard) return;
      mutateDoc((draft) => {
        const target = findNode(draft.elements, id);
        if (!target) return;
        target.style = structuredClone(styleClipboard.style);
        target.states = structuredClone(styleClipboard.states);
        target.motion = structuredClone(styleClipboard.motion);
      });
      setAnimTick((t) => t + 1);
      setStatus("Style pasted");
    },
    [mutateDoc, styleClipboard],
  );

  const handleDropNode = useCallback(
    ({ targetId, widget, draggedNodeId }) => {
      if (widget) {
        const created = makeWidget(widget);
        mutateDoc((draft) => {
          if (targetId === "__root__") {
            draft.elements.push(created);
            return;
          }
          const target = findNode(draft.elements, targetId);
          if (target && target.kind === "section" && target.children[0]?.kind === "column") {
            target.children[0].children.push(created);
          } else if (target && canAcceptChildren(target)) {
            target.children.push(created);
          } else {
            const loc = findParentList(draft.elements, targetId);
            if (loc) loc.list.splice(loc.index + 1, 0, created);
          }
        });
        setSelectedId(created.id);
        return;
      }
      if (draggedNodeId && draggedNodeId !== targetId) {
        mutateDoc((draft) => {
          if (targetId !== "__root__" && isDescendant(draft.elements, draggedNodeId, targetId)) {
            return;
          }
          const src = findParentList(draft.elements, draggedNodeId);
          if (!src) return;
          const [moved] = src.list.splice(src.index, 1);
          if (targetId === "__root__") {
            draft.elements.push(moved);
            return;
          }
          const target = findNode(draft.elements, targetId);
          if (target && canAcceptChildren(target)) {
            target.children.push(moved);
          } else {
            const dst = findParentList(draft.elements, targetId);
            if (dst) dst.list.splice(dst.index, 0, moved);
            else draft.elements.push(moved);
          }
        });
      }
    },
    [mutateDoc],
  );

  const handleResizeColumns = useCallback(
    (leftId, leftWidth, rightId, rightWidth, commitHistory = false) => {
      mutateDoc((draft) => {
        const left = findNode(draft.elements, leftId);
        if (left) left.settings.width = String(Math.round(leftWidth));
        if (rightId && rightWidth != null) {
          const right = findNode(draft.elements, rightId);
          if (right) right.settings.width = String(Math.round(rightWidth));
        }
      }, commitHistory);
    },
    [mutateDoc],
  );

  // Keyboard shortcuts
  useEffect(() => {
    const onKey = (e) => {
      const tag = document.activeElement?.tagName;
      const typing = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        handleSave();
      } else if ((e.ctrlKey || e.metaKey) && e.altKey && e.key.toLowerCase() === "c" && selectedId && !typing) {
        e.preventDefault();
        handleCopyStyle(selectedId);
      } else if ((e.ctrlKey || e.metaKey) && e.altKey && e.key.toLowerCase() === "v" && selectedId && !typing) {
        e.preventDefault();
        handlePasteStyle(selectedId);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !typing) {
        e.preventDefault();
        if (e.shiftKey) handleRedo();
        else handleUndo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "d" && selectedId && !typing) {
        e.preventDefault();
        handleNodeAction("duplicate", selectedId);
      } else if ((e.key === "Delete" || e.key === "Backspace") && selectedId && !typing) {
        e.preventDefault();
        handleNodeAction("delete", selectedId);
      } else if (e.key === "Escape") {
        setExportOpen(false);
        setMediaOpen(false);
        setCtxMenu(null);
      }
    };
    const closeCtx = () => setCtxMenu(null);
    window.addEventListener("keydown", onKey);
    window.addEventListener("click", closeCtx);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("click", closeCtx);
    };
  }, [handleSave, handleUndo, handleRedo, handleNodeAction, handleCopyStyle, handlePasteStyle, selectedId]);

  // Live Export code fetch
  const fetchExport = useCallback(
    async (fmt) => {
      setExportFormat(fmt);
      setExportBusy(true);
      setCopied(false);
      try {
        if (!exportUrl) {
          setExportCode(JSON.stringify(doc, null, 2));
          setExportBusy(false);
          return;
        }
        const resp = await fetch(exportUrl, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ csrf_token: config.csrf, format: fmt, document: doc }),
        });
        setExportCode(await resp.text());
      } catch {
        setExportCode("// Export failed");
      } finally {
        setExportBusy(false);
      }
    },
    [config.postId, config.csrf, doc],
  );

  const openExport = (fmt = doc.mode === "mobile" ? "react-native" : "react-native") => {
    setExportOpen(true);
    fetchExport(fmt);
  };

  const openMedia = (cb) => {
    setMediaCallback(() => cb);
    setMediaOpen(true);
    fetch("/admin/visual/media")
      .then((r) => r.json())
      .then((list) => setMediaItems(Array.isArray(list) ? list : []))
      .catch(() => setMediaItems([]));
  };

  const saveAsTemplate = async () => {
    if (!templateName.trim()) return;
    const resp = await fetch("/admin/visual/templates", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        csrf_token: config.csrf,
        name: templateName.trim(),
        kind: doc.mode === "mobile" ? "mobile" : "section",
        document: doc,
      }),
    });
    if (resp.ok) {
      setTemplateName("");
      setStatus("Template saved");
      fetch("/admin/visual/templates")
        .then((r) => r.json())
        .then((list) => {
          if (Array.isArray(list)) setSavedTemplates(list);
        })
        .catch(() => {});
    }
  };

  const insertGlobalComponent = (tpl) => {
    const node = makeWidget("text");
    node.name = `Global: ${tpl.name}`;
    node.settings = { global_id: String(tpl.id), text: tpl.name };
    mutateDoc((draft) => {
      draft.elements.push(node);
    });
    setSelectedId(node.id);
    setStatus(`Inserted Global: ${tpl.name}`);
  };

  const downloadLiveExport = () => {
    const ext = exportFormat === "react-native" ? "tsx" : exportFormat === "json" ? "json" : "html";
    const slug = (config.title || "rusto-screen").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "rusto-screen";
    const blob = new Blob([exportCode], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${slug}.${ext}`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const applyImportJson = () => {
    setImportError("");
    try {
      const parsed = JSON.parse(importDraft);
      const next = normalizeDoc(parsed.document || parsed);
      setUndoStack((u) => [...u.slice(-39), JSON.stringify(doc)]);
      setRedoStack([]);
      setDoc(next);
      setDirty(true);
      setSelectedId("");
      setExportOpen(false);
      setStatus("Imported JSON — click Save");
    } catch {
      setImportError("Invalid JSON. Paste a valid Rusto document.");
    }
  };

  const insertStarter = (starter, replace) => {
    const parsed = normalizeDoc(starter.document);
    mutateDoc((draft) => {
      if (replace) {
        draft.mode = parsed.mode;
        draft.tokens = { ...draft.tokens, ...parsed.tokens };
        draft.elements = parsed.elements.map(cloneWithFreshIds);
      } else {
        draft.elements.push(...parsed.elements.map(cloneWithFreshIds));
      }
    });
    if (replace && parsed.mode === "mobile") setDevice("mobile");
    if (replace && parsed.mode === "web") setDevice("desktop");
    setSelectedId("");
    setAnimTick((t) => t + 1);
  };

  const selectedNode = useMemo(() => (selectedId ? findNode(doc.elements, selectedId) : null), [doc, selectedId]);

  const groupedWidgets = useMemo(() => {
    const q = search.trim().toLowerCase();
    const groups = { basic: [], mobile: [], pro: [], cms: [] };
    for (const w of config.widgets) {
      if (q && !w.label.toLowerCase().includes(q) && !w.id.toLowerCase().includes(q)) continue;
      const cat = groups[w.category] ? w.category : "pro";
      groups[cat].push(w);
    }
    return groups;
  }, [config.widgets, search]);

  const bpKey = device === "custom" ? "desktop" : device;

  return (
    <div className="rusto-studio">
      <header className="rusto-topbar">
        <div className="rusto-top-left">
          <a className="rusto-back" href={config.backHref} title="Back to post editor">
            <ArrowLeft size={15} />
          </a>
          <div className="rusto-brand">
            <span className="rusto-logo">R</span>
            <div>
              <strong>Rusto</strong>
              <span className="rusto-doc-title">{config.title}</span>
            </div>
          </div>
          <div className="rusto-mode-switch" role="group" aria-label="Target mode">
            <button
              type="button"
              className={doc.mode !== "mobile" ? "is-active" : ""}
              onClick={() => {
                mutateDoc((d) => {
                  d.mode = "web";
                });
                if (device === "mobile") setDevice("desktop");
              }}
            >
              <Monitor size={13} /> Web
            </button>
            <button
              type="button"
              className={doc.mode === "mobile" ? "is-active" : ""}
              onClick={() => {
                mutateDoc((d) => {
                  d.mode = "mobile";
                });
                setDevice("mobile");
              }}
            >
              <Smartphone size={13} /> Mobile App
            </button>
          </div>
        </div>

        <div className="rusto-top-center">
          <div className="rusto-bp-bar" role="group" aria-label="Responsive breakpoint">
            <button
              type="button"
              className={device === "desktop" ? "is-active" : ""}
              title="Desktop"
              onClick={() => setDevice("desktop")}
            >
              <Monitor size={14} />
            </button>
            <button
              type="button"
              className={device === "tablet" ? "is-active" : ""}
              title="Tablet (768px)"
              onClick={() => setDevice("tablet")}
            >
              <Tablet size={14} />
            </button>
            <button
              type="button"
              className={device === "mobile" ? "is-active" : ""}
              title="Mobile (390px)"
              onClick={() => setDevice("mobile")}
            >
              <Smartphone size={14} />
            </button>
            <button
              type="button"
              className={device === "custom" ? "is-active" : ""}
              title="Custom width"
              onClick={() => setDevice("custom")}
            >
              px
            </button>
          </div>
          {device === "custom" ? (
            <input
              type="number"
              className="rusto-width-input"
              aria-label="Custom viewport width in px"
              min={320}
              max={1600}
              step={20}
              value={customWidth}
              onChange={(e) => setCustomWidth(Math.max(320, Math.min(1600, Number(e.target.value) || 1024)))}
            />
          ) : null}
          <select
            className="rusto-zoom"
            aria-label="Page layout mode"
            title="Page layout mode"
            value={
              doc.layout === "canvas" && doc.settings?.global_chrome === "yes"
                ? "canvas-chrome"
                : doc.layout || "theme"
            }
            onChange={(e) =>
              mutateDoc((d) => {
                if (e.target.value === "canvas-chrome") {
                  d.layout = "canvas";
                  d.settings = { ...(d.settings || {}), global_chrome: "yes" };
                } else {
                  d.layout = e.target.value;
                  if (d.settings?.global_chrome) delete d.settings.global_chrome;
                }
              })
            }
          >
            <option value="theme">Theme</option>
            <option value="full-width">Full Width</option>
            <option value="canvas">Blank Canvas</option>
            <option value="canvas-chrome">Canvas + Global Header/Footer</option>
          </select>
          <select
            className="rusto-zoom"
            aria-label="Canvas zoom"
            value={zoom}
            onChange={(e) => setZoom(Number(e.target.value))}
          >
            <option value={55}>55%</option>
            <option value={75}>75%</option>
            <option value={100}>100%</option>
            <option value={125}>125%</option>
          </select>
          <button
            type="button"
            className={`rusto-icon-btn ${showLeft ? "is-on" : ""}`}
            title="Toggle left panel"
            onClick={() => setShowLeft((v) => !v)}
          >
            <PanelLeft size={14} />
          </button>
          <button
            type="button"
            className={`rusto-icon-btn ${showRight ? "is-on" : ""}`}
            title="Toggle right inspector"
            onClick={() => setShowRight((v) => !v)}
          >
            <PanelRight size={14} />
          </button>
          <button type="button" className="rusto-icon-btn" title="Undo (Ctrl+Z)" disabled={!undoStack.length} onClick={handleUndo}>
            <Undo2 size={14} />
          </button>
          <button type="button" className="rusto-icon-btn" title="Redo" disabled={!redoStack.length} onClick={handleRedo}>
            <Redo2 size={14} />
          </button>
          <button
            type="button"
            className={`rusto-btn-ghost ${livePreview ? "is-live-cms" : ""}`}
            title="Toggle Live CMS Data Preview on Canvas"
            aria-pressed={livePreview}
            onClick={() => setLivePreview((v) => !v)}
          >
            <Database size={13} /> {livePreview ? "Live CMS" : "Tokens"}
          </button>
          <button
            type="button"
            className="rusto-btn-ghost"
            title="Play animations on canvas"
            onClick={() => setAnimTick((t) => t + 1)}
          >
            <Play size={13} /> Play
          </button>
        </div>

        <div className="rusto-top-right">
          <span className="rusto-status" role="status">
            {dirty ? "Unsaved" : status}
          </span>
          <button type="button" className="rusto-btn-ghost" onClick={() => openExport("react-native")}>
            <Code2 size={14} /> Export Code
          </button>
          <a className="rusto-btn-ghost" href={config.previewHref} target="_blank" rel="noreferrer">
            <ExternalLink size={13} /> Preview
          </a>
          <button type="button" className="rusto-btn-primary" onClick={handleSave}>
            <Save size={14} /> Save
          </button>
        </div>
      </header>

      <div
        className="rusto-workspace"
        style={{
          gridTemplateColumns: `${showLeft ? "268px" : "0px"} minmax(0, 1fr) ${showRight ? "310px" : "0px"}`,
        }}
      >
        {showLeft ? (
        <aside className="rusto-left">
          <div className="rusto-tabs" role="tablist">
            <button type="button" role="tab" aria-selected={leftTab === "elements"} onClick={() => setLeftTab("elements")}>
              <Blocks size={13} /> Elements
            </button>
            <button type="button" role="tab" aria-selected={leftTab === "layers"} onClick={() => setLeftTab("layers")}>
              <Layers size={13} /> Layers
            </button>
            <button type="button" role="tab" aria-selected={leftTab === "templates"} onClick={() => setLeftTab("templates")}>
              <LayoutGrid size={13} /> Kits
            </button>
            <button type="button" role="tab" aria-selected={leftTab === "tokens"} onClick={() => setLeftTab("tokens")}>
              <Palette size={13} /> Tokens
            </button>
          </div>

          <div className="rusto-left-scroll">
            {leftTab === "elements" ? (
              <div className="rusto-elements-pane">
                <input
                  className="rusto-search"
                  type="search"
                  placeholder="Search 64 widgets…"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                />
                <div className="rusto-cat">
                  <h4>Layout Containers</h4>
                  <div className="rusto-layout-btns">
                    <button
                      type="button"
                      onClick={() => {
                        const s = makeSection(1);
                        mutateDoc((d) => d.elements.push(s));
                        setSelectedId(s.id);
                      }}
                    >
                      <Plus size={12} /> Section
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        const s = makeSection(2);
                        mutateDoc((d) => d.elements.push(s));
                        setSelectedId(s.id);
                      }}
                    >
                      <Plus size={12} /> 2 Columns
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        const c = makeContainer("flex");
                        mutateDoc((d) => d.elements.push(c));
                        setSelectedId(c.id);
                      }}
                    >
                      <Plus size={12} /> Flex Box
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        const c = makeContainer("grid");
                        mutateDoc((d) => d.elements.push(c));
                        setSelectedId(c.id);
                      }}
                    >
                      <Plus size={12} /> CSS Grid
                    </button>
                  </div>
                </div>

                {[
                  ["mobile", "Mobile App UI (RN Ready)"],
                  ["basic", "Basic Elements"],
                  ["pro", "Pro Blocks"],
                  ["cms", "Dynamic CMS"],
                ].map(([key, title]) =>
                  groupedWidgets[key].length > 0 ? (
                    <div key={key} className="rusto-cat">
                      <h4>{title}</h4>
                      <div className="rusto-widget-grid">
                        {groupedWidgets[key].map((w) => (
                          <button
                            key={w.id}
                            type="button"
                            className="rusto-widget-tile"
                            draggable
                            onDragStart={(e) => {
                              e.dataTransfer.setData("application/x-rusto-widget", w.id);
                              e.dataTransfer.effectAllowed = "copy";
                            }}
                            onClick={() => addWidget(w.id)}
                          >
                            {w.label}
                          </button>
                        ))}
                      </div>
                    </div>
                  ) : null,
                )}
              </div>
            ) : null}

            {leftTab === "layers" ? (
              <div className="rusto-layers-pane">
                {doc.elements.length === 0 ? (
                  <p className="rusto-muted">No layers yet.</p>
                ) : (
                  <LayerTree
                    nodes={doc.elements}
                    selectedId={selectedId}
                    onSelect={setSelectedId}
                    onAction={handleNodeAction}
                  />
                )}
              </div>
            ) : null}

            {leftTab === "templates" ? (
              <div className="rusto-kits-pane">
                <div className="rusto-save-tpl">
                  <input
                    placeholder="Save layout as Kit / Global…"
                    value={templateName}
                    onChange={(e) => setTemplateName(e.target.value)}
                  />
                  <button type="button" className="rusto-btn-sm" onClick={saveAsTemplate}>
                    Save Kit
                  </button>
                </div>
                {savedTemplates.length > 0 ? (
                  <div className="rusto-cat">
                    <h4>Your Saved Kits &amp; Globals</h4>
                    {savedTemplates.map((tpl) => (
                      <div key={tpl.id} className="rusto-kit-card">
                        <div>
                          <strong>{tpl.name}</strong>
                          <span className="rusto-kit-badge">#{tpl.id}</span>
                        </div>
                        <div className="rusto-kit-actions">
                          <button type="button" className="rusto-btn-sm" onClick={() => insertStarter(tpl, false)}>
                            Copy
                          </button>
                          <button type="button" className="rusto-btn-ghost" onClick={() => insertGlobalComponent(tpl)}>
                            Synced Global
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                ) : null}
                <div className="rusto-cat">
                  <h4>Built-In Starter Kits</h4>
                </div>
                {(config.starters || []).map((st, idx) => (
                  <div key={idx} className="rusto-kit-card">
                    <div>
                      <strong>{st.name}</strong>
                      <span className="rusto-kit-badge">{st.document?.mode === "mobile" ? "Mobile App" : st.kind}</span>
                    </div>
                    <div className="rusto-kit-actions">
                      <button type="button" className="rusto-btn-sm" onClick={() => insertStarter(st, false)}>
                        Insert
                      </button>
                      <button type="button" className="rusto-btn-ghost" onClick={() => insertStarter(st, true)}>
                        Replace
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            ) : null}

            {leftTab === "tokens" ? (
              <div className="rusto-tokens-pane">
                <p className="rusto-muted">Global design tokens apply across Web CSS variables and React Native TOKENS.</p>
                {[
                  ["primary", "Primary Brand"],
                  ["secondary", "Secondary Accent"],
                  ["surface", "Surface Background"],
                  ["ink", "Primary Text"],
                  ["muted", "Muted Text"],
                ].map(([key, label]) => (
                  <label key={key} className="rusto-field">
                    <span>{label}</span>
                    <div className="rusto-color-row">
                      <input
                        type="color"
                        value={doc.tokens?.[key] || "#3b6cf4"}
                        onChange={(e) =>
                          mutateDoc((d) => {
                            d.tokens[key] = e.target.value;
                          })
                        }
                      />
                      <input
                        value={doc.tokens?.[key] || ""}
                        onChange={(e) =>
                          mutateDoc((d) => {
                            d.tokens[key] = e.target.value;
                          })
                        }
                      />
                    </div>
                  </label>
                ))}
                <label className="rusto-field">
                  <span>Global Border Radius</span>
                  <input
                    value={doc.tokens?.radius || "14px"}
                    onChange={(e) =>
                      mutateDoc((d) => {
                        d.tokens.radius = e.target.value;
                      })
                    }
                  />
                </label>
                <label className="rusto-field">
                  <span>Canvas Background</span>
                  <input
                    value={doc.settings?.background || ""}
                    placeholder="#ffffff"
                    onChange={(e) =>
                      mutateDoc((d) => {
                        d.settings.background = e.target.value;
                      })
                    }
                  />
                </label>
              </div>
            ) : null}
          </div>
        </aside>
        ) : <div />}

        {loaded ? (
          <Canvas
            doc={doc}
            selectedId={selectedId}
            device={device}
            customWidth={customWidth}
            activeState={activeState}
            zoom={zoom}
            animTick={animTick}
            iconMap={iconMap}
            cmsPreview={livePreview ? cmsPreview : null}
            hasCopiedStyle={Boolean(styleClipboard)}
            onSelect={setSelectedId}
            onSetState={setActiveState}
            onCopyStyle={handleCopyStyle}
            onPasteStyle={handlePasteStyle}
            onResizeColumns={handleResizeColumns}
            onQuickText={(id, val) =>
              mutateDoc((draft) => {
                const n = findNode(draft.elements, id);
                if (n) n.settings.text = val;
              })
            }
            onQuickBody={(id, val) =>
              mutateDoc((draft) => {
                const n = findNode(draft.elements, id);
                if (n) n.settings.body = val;
              })
            }
            onAction={handleNodeAction}
            onContextMenuNode={setCtxMenu}
            onDropNode={handleDropNode}
          />
        ) : (
          <div className="rusto-stage">
            <p className="rusto-muted">Loading Rusto Studio…</p>
          </div>
        )}

        {showRight ? (
        <Inspector
          node={selectedNode}
          doc={doc}
          icons={config.icons}
          postTypes={config.postTypes}
          device={device}
          activeState={activeState}
          hasCopiedStyle={Boolean(styleClipboard)}
          onSetState={setActiveState}
          onCopyStyle={handleCopyStyle}
          onPasteStyle={handlePasteStyle}
          onUpdateNode={(id, fn) =>
            mutateDoc((draft) => {
              const target = findNode(draft.elements, id);
              if (target) fn(target);
            })
          }
          onUpdateStyle={(id, key, value) =>
            mutateDoc((draft) => {
              const target = findNode(draft.elements, id);
              if (!target) return;
              const bucket =
                activeState === "normal"
                  ? (target.style[bpKey] = target.style[bpKey] || {})
                  : (target.states[activeState] = target.states[activeState] || {});
              if (value === "") delete bucket[key];
              else bucket[key] = value;
            })
          }
          onUpdateMotion={(id, key, value) => {
            mutateDoc((draft) => {
              const target = findNode(draft.elements, id);
              if (!target) return;
              target.motion = target.motion || {};
              target.motion[key] = value;
              if (key === "preset" && value === "custom" && !target.motion.custom) {
                target.motion.custom = {
                  from_opacity: 0,
                  to_opacity: 1,
                  from_y: 28,
                  to_y: 0,
                  from_x: 0,
                  to_x: 0,
                  from_scale: 0.92,
                  to_scale: 1,
                  from_rotate: 0,
                  to_rotate: 0,
                  from_blur: 0,
                  to_blur: 0,
                };
              }
            });
            setAnimTick((t) => t + 1);
          }}
          onUpdateCustomKf={(id, key, value) => {
            mutateDoc((draft) => {
              const target = findNode(draft.elements, id);
              if (!target) return;
              target.motion = target.motion || {};
              target.motion.custom = target.motion.custom || {};
              target.motion.custom[key] = value;
            });
            setAnimTick((t) => t + 1);
          }}
          onOpenMedia={openMedia}
          onReplayMotion={() => setAnimTick((t) => t + 1)}
        />
        ) : <div />}
      </div>

      {ctxMenu ? (
        <div
          className="rusto-ctx-menu"
          role="menu"
          style={{ top: `${Math.min(ctxMenu.y, window.innerHeight - 240)}px`, left: `${Math.min(ctxMenu.x, window.innerWidth - 200)}px` }}
          onClick={(e) => e.stopPropagation()}
        >
          <button type="button" role="menuitem" onClick={() => { handleNodeAction("duplicate", ctxMenu.nodeId); setCtxMenu(null); }}>
            Duplicate (Ctrl+D)
          </button>
          <button type="button" role="menuitem" onClick={() => { handleCopyStyle(ctxMenu.nodeId); setCtxMenu(null); }}>
            Copy Style &amp; Motion
          </button>
          <button type="button" role="menuitem" disabled={!styleClipboard} onClick={() => { handlePasteStyle(ctxMenu.nodeId); setCtxMenu(null); }}>
            Paste Style &amp; Motion
          </button>
          <button type="button" role="menuitem" onClick={() => { handleNodeAction("wrap-flex", ctxMenu.nodeId); setCtxMenu(null); }}>
            Wrap in Flex Container
          </button>
          <button type="button" role="menuitem" onClick={() => { handleNodeAction("up", ctxMenu.nodeId); setCtxMenu(null); }}>
            Move Up
          </button>
          <button type="button" role="menuitem" onClick={() => { handleNodeAction("down", ctxMenu.nodeId); setCtxMenu(null); }}>
            Move Down
          </button>
          <button type="button" role="menuitem" onClick={() => { handleNodeAction("toggle-lock", ctxMenu.nodeId); setCtxMenu(null); }}>
            Lock / Unlock
          </button>
          <button type="button" role="menuitem" className="danger" onClick={() => { handleNodeAction("delete", ctxMenu.nodeId); setCtxMenu(null); }}>
            Delete
          </button>
        </div>
      ) : null}

      {exportOpen ? (
        <div className="rusto-modal-backdrop" onClick={() => setExportOpen(false)}>
          <div className="rusto-modal" role="dialog" aria-modal="true" aria-label="Export Code" onClick={(e) => e.stopPropagation()}>
            <div className="rusto-modal-head">
              <div className="rusto-modal-title">
                <Sparkles size={16} />
                <h3>Export Code (Web &amp; React Native)</h3>
              </div>
              <button type="button" className="rusto-icon-btn" onClick={() => setExportOpen(false)}>
                <X size={16} />
              </button>
            </div>
            <div className="rusto-modal-bar">
              <div className="rusto-seg">
                {[
                  ["react-native", "React Native (.tsx)"],
                  ["html", "Standalone HTML/CSS"],
                  ["json", "Rusto JSON"],
                  ["import", "Import JSON"],
                ].map(([fmt, label]) => (
                  <button
                    key={fmt}
                    type="button"
                    className={exportFormat === fmt ? "is-active" : ""}
                    onClick={() => {
                      if (fmt === "import") {
                        setExportFormat("import");
                        setImportError("");
                      } else {
                        fetchExport(fmt);
                      }
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
              {exportFormat !== "import" ? (
              <div className="rusto-modal-actions">
                <button
                  type="button"
                  className="rusto-btn-ghost"
                  onClick={() => {
                    navigator.clipboard?.writeText(exportCode);
                    setCopied(true);
                  }}
                >
                  <Copy size={13} /> {copied ? "Copied!" : "Copy"}
                </button>
                <button type="button" className="rusto-btn-primary" onClick={downloadLiveExport}>
                  <Download size={13} /> Download
                </button>
              </div>
              ) : null}
            </div>
            {exportFormat === "import" ? (
              <div className="rusto-import-pane">
                <p className="rusto-muted">Paste any Rusto JSON document (or load a .json file) to replace the current canvas.</p>
                <input
                  type="file"
                  accept=".json,application/json"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (!file) return;
                    file.text().then((txt) => setImportDraft(txt));
                  }}
                />
                <textarea
                  rows={14}
                  placeholder='{"version": 1, "layout": "canvas", "elements": [...]}'
                  value={importDraft}
                  onChange={(e) => setImportDraft(e.target.value)}
                />
                {importError ? <p className="rusto-import-err">{importError}</p> : null}
                <button type="button" className="rusto-btn-primary" onClick={applyImportJson}>
                  <Upload size={13} /> Load into Canvas
                </button>
              </div>
            ) : (
            <pre className="rusto-code-view">
              <code>{exportBusy ? "Generating code…" : exportCode}</code>
            </pre>
            )}
          </div>
        </div>
      ) : null}

      {mediaOpen ? (
        <div className="rusto-modal-backdrop" onClick={() => setMediaOpen(false)}>
          <div className="rusto-modal rusto-modal-sm" role="dialog" aria-modal="true" aria-label="Media Picker" onClick={(e) => e.stopPropagation()}>
            <div className="rusto-modal-head">
              <h3>Media Library</h3>
              <button type="button" className="rusto-icon-btn" onClick={() => setMediaOpen(false)}>
                <X size={16} />
              </button>
            </div>
            {mediaItems.length === 0 ? (
              <p className="rusto-muted">No images uploaded yet. Upload images in Admin → Media.</p>
            ) : (
              <div className="rusto-media-grid">
                {mediaItems.map((m, i) => (
                  <button
                    key={i}
                    type="button"
                    className="rusto-media-item"
                    onClick={() => {
                      mediaCallback?.(m.url);
                      setMediaOpen(false);
                    }}
                  >
                    <img src={m.url} alt={m.name} />
                    <span>{m.name}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}
