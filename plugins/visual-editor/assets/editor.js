(() => {
  const root = document.getElementById("ve-app");
  if (!root) return;

  const postId = root.dataset.postId;
  const csrf = root.dataset.csrf;
  const canvas = document.getElementById("ve-canvas");
  const widgetsEl = document.getElementById("ve-widgets");
  const inspector = document.getElementById("ve-inspector");
  const nav = document.getElementById("ve-nav");
  const live = document.getElementById("ve-live");
  const status = document.getElementById("ve-status");
  const catalog = JSON.parse(root.dataset.widgets || "[]");

  let documentState = { version: 1, settings: {}, elements: [] };
  let selectedId = "";
  let device = "desktop";
  let undo = [];
  let redo = [];
  let media = [];

  const announce = (message) => {
    live.textContent = "";
    setTimeout(() => {
      live.textContent = message;
    }, 20);
  };

  const snapshot = () => JSON.stringify(documentState);
  const pushHistory = () => {
    undo.push(snapshot());
    if (undo.length > 40) undo.shift();
    redo = [];
  };

  const restore = (raw) => {
    documentState = JSON.parse(raw);
    render();
  };

  const uid = () => `e${Math.random().toString(36).slice(2, 8)}${Date.now().toString(36).slice(-3)}`;

  const walk = (nodes, fn, parent = null) => {
    nodes.forEach((node, index) => {
      fn(node, parent, index);
      walk(node.children || [], fn, node);
    });
  };

  const findNode = (id) => {
    let found = null;
    walk(documentState.elements, (node) => {
      if (node.id === id) found = node;
    });
    return found;
  };

  const findParent = (id) => {
    let found = null;
    walk(documentState.elements, (node, parent) => {
      if (node.id === id) found = parent;
    });
    return found;
  };

  const defaultSettings = (widget) => {
    const settings = { text: widget === "heading" ? "Heading" : "Text" };
    if (widget === "button") settings.href = "/";
    if (widget === "image") settings.src = "";
    if (["tabs", "accordion", "toggle", "icon-list", "gallery", "slides", "form", "price-list", "social"].includes(widget)) {
      settings.items = widget === "form" ? "text|Name|name\nemail|Email|email\ntextarea|Message|message" : "First|Body\nSecond|More";
    }
    if (widget === "counter" || widget === "progress" || widget === "rating") settings.number = "70";
    if (widget === "spacer") settings.size = "40";
    if (widget === "heading") settings.tag = "h2";
    return settings;
  };

  const makeWidget = (widget) => ({
    id: uid(),
    kind: "widget",
    widget,
    settings: defaultSettings(widget),
    style: { desktop: {}, tablet: {}, mobile: {} },
    children: [],
  });

  const makeColumn = (width) => ({
    id: uid(),
    kind: "column",
    widget: "",
    settings: { width: String(width) },
    style: { desktop: {}, tablet: {}, mobile: {} },
    children: [],
  });

  const makeSection = (columns) => ({
    id: uid(),
    kind: "section",
    widget: "",
    settings: {},
    style: { desktop: {}, tablet: {}, mobile: {} },
    children: Array.from({ length: columns }, () => makeColumn(Math.round(100 / columns))),
  });

  const targetColumn = () => {
    const selected = findNode(selectedId);
    if (selected?.kind === "column") return selected;
    if (selected?.kind === "widget") {
      const parent = findParent(selected.id);
      if (parent?.kind === "column") return parent;
    }
    let last = null;
    walk(documentState.elements, (node) => {
      if (node.kind === "column") last = node;
    });
    if (!last) {
      const section = makeSection(1);
      documentState.elements.push(section);
      last = section.children[0];
    }
    return last;
  };

  const addWidget = (widget) => {
    pushHistory();
    const column = targetColumn();
    const node = makeWidget(widget);
    column.children.push(node);
    selectedId = node.id;
    render();
    announce(`${widget} added`);
  };

  const styleOf = (node) => {
    node.style = node.style || { desktop: {}, tablet: {}, mobile: {} };
    node.style[device] = node.style[device] || {};
    return node.style[device];
  };

  const renderCanvasNode = (node) => {
    const wrap = document.createElement("div");
    wrap.className = `ve-node${node.id === selectedId ? " is-selected" : ""}`;
    wrap.dataset.id = node.id;
    wrap.tabIndex = 0;
    const handle = document.createElement("button");
    handle.type = "button";
    handle.className = "ve-handle secondary";
    handle.textContent = "Move";
    handle.setAttribute("aria-label", `Move ${node.kind === "widget" ? node.widget : node.kind}`);
    wrap.append(handle);

    if (node.kind === "section" || node.kind === "container") {
      const row = document.createElement("div");
      row.className = "ve-row";
      (node.children || []).forEach((child) => row.append(renderCanvasNode(child)));
      wrap.append(row);
    } else if (node.kind === "column") {
      wrap.style.flex = `1 1 ${node.settings?.width || 100}%`;
      if (!(node.children || []).length) {
        const empty = document.createElement("p");
        empty.className = "ve-empty";
        empty.textContent = "Drop a widget here";
        wrap.append(empty);
      }
      (node.children || []).forEach((child) => wrap.append(renderCanvasNode(child)));
    } else {
      const preview = document.createElement("div");
      preview.className = "ve-widget";
      preview.textContent = node.settings?.text || node.widget;
      wrap.append(preview);
    }

    wrap.addEventListener("click", (event) => {
      event.stopPropagation();
      selectedId = node.id;
      render();
    });
    wrap.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        selectedId = node.id;
        render();
      }
    });
    bindDrag(handle, wrap, node);
    return wrap;
  };

  const bindDrag = (handle, item, node) => {
    handle.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      const parent = findParent(node.id);
      const siblings = parent ? parent.children : documentState.elements;
      const list = item.parentElement;
      if (!list) return;
      handle.setPointerCapture(event.pointerId);
      handle.classList.add("dragging");
      const startY = event.clientY;
      const onMove = (moveEvent) => {
        if (moveEvent.pointerId !== event.pointerId) return;
        item.style.translate = `0 ${moveEvent.clientY - startY}px`;
      };
      const onUp = (upEvent) => {
        if (upEvent.pointerId !== event.pointerId) return;
        handle.releasePointerCapture(event.pointerId);
        handle.classList.remove("dragging");
        item.style.translate = "";
        handle.removeEventListener("pointermove", onMove);
        handle.removeEventListener("pointerup", onUp);
        const delta = upEvent.clientY - startY;
        const index = siblings.findIndex((entry) => entry.id === node.id);
        const next = delta > 24 ? index + 1 : delta < -24 ? index - 1 : index;
        if (next !== index && next >= 0 && next < siblings.length) {
          pushHistory();
          const [moved] = siblings.splice(index, 1);
          siblings.splice(next, 0, moved);
          render();
          announce("Element moved");
        }
      };
      handle.addEventListener("pointermove", onMove);
      handle.addEventListener("pointerup", onUp);
    });
  };

  const moveSelected = (direction) => {
    const parent = findParent(selectedId);
    const siblings = parent ? parent.children : documentState.elements;
    const index = siblings.findIndex((node) => node.id === selectedId);
    const next = index + direction;
    if (index < 0 || next < 0 || next >= siblings.length) return;
    pushHistory();
    const [moved] = siblings.splice(index, 1);
    siblings.splice(next, 0, moved);
    render();
    announce("Element moved");
  };

  const renderInspector = () => {
    const node = findNode(selectedId);
    inspector.replaceChildren();
    const title = document.createElement("h2");
    title.textContent = node ? (node.kind === "widget" ? node.widget : node.kind) : "Page";
    inspector.append(title);
    if (!node) {
      inspector.append(field("Background", "background", documentState.settings.background || "", (value) => {
        documentState.settings.background = value;
      }));
      return;
    }
    const settings = node.settings || {};
    ["text", "body", "tag", "href", "src", "alt", "items", "number", "size", "price", "label", "icon", "anchor", "when", "html", "dynamic", "width", "global_id"].forEach((key) => {
      if (settings[key] === undefined && !["text", "body", "href", "src", "items"].includes(key)) return;
      if (node.kind !== "widget" && key !== "width") return;
      if (node.kind === "column" && key !== "width") return;
      inspector.append(field(key, key, settings[key] || "", (value) => {
        node.settings[key] = value;
        renderCanvasOnly();
      }));
    });
    if (node.kind === "widget" && (node.widget === "image" || node.widget === "gallery")) {
      const pick = document.createElement("label");
      pick.textContent = "Media library";
      const select = document.createElement("select");
      select.innerHTML = `<option value="">Choose an upload</option>` + media.map((item) => `<option value="${item.url}">${item.name}</option>`).join("");
      select.addEventListener("change", () => {
        pushHistory();
        if (node.widget === "gallery") {
          node.settings.items = `${node.settings.items || ""}\n${select.value}`.trim();
        } else {
          node.settings.src = select.value;
          node.settings.alt = select.selectedOptions[0]?.textContent || "";
        }
        render();
      });
      pick.append(select);
      inspector.append(pick);
    }
    const style = styleOf(node);
    ["color", "background", "font_size", "padding", "margin", "text_align", "hide", "motion", "custom_css"].forEach((key) => {
      inspector.append(field(`${device} ${key}`, key, style[key] || "", (value) => {
        style[key] = value;
      }));
    });
    const actions = document.createElement("div");
    actions.className = "ve-item-actions";
    actions.append(
      actionButton("Move up", () => moveSelected(-1)),
      actionButton("Move down", () => moveSelected(1)),
      actionButton("Duplicate", () => {
        const parent = findParent(node.id);
        const siblings = parent ? parent.children : documentState.elements;
        const index = siblings.findIndex((entry) => entry.id === node.id);
        pushHistory();
        const copy = JSON.parse(JSON.stringify(node));
        const reid = (entry) => {
          entry.id = uid();
          (entry.children || []).forEach(reid);
        };
        reid(copy);
        siblings.splice(index + 1, 0, copy);
        selectedId = copy.id;
        render();
      }),
      actionButton("Delete", () => {
        const parent = findParent(node.id);
        const siblings = parent ? parent.children : documentState.elements;
        pushHistory();
        const index = siblings.findIndex((entry) => entry.id === node.id);
        siblings.splice(index, 1);
        selectedId = "";
        render();
      }),
    );
    inspector.append(actions);
  };

  const field = (label, name, value, onChange) => {
    const wrap = document.createElement("label");
    wrap.textContent = label;
    const input = name === "items" || name === "body" || name === "html" || name === "custom_css" ? document.createElement("textarea") : document.createElement("input");
    input.value = value;
    input.name = name;
    input.addEventListener("change", () => {
      pushHistory();
      onChange(input.value);
    });
    wrap.append(input);
    return wrap;
  };

  const actionButton = (label, onClick) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "secondary";
    button.textContent = label;
    button.addEventListener("click", onClick);
    return button;
  };

  const renderNav = () => {
    nav.replaceChildren();
    walk(documentState.elements, (node) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "secondary";
      button.textContent = node.kind === "widget" ? node.widget : node.kind;
      button.addEventListener("click", () => {
        selectedId = node.id;
        render();
      });
      nav.append(button);
    });
  };

  const renderCanvasOnly = () => {
    canvas.replaceChildren();
    if (!documentState.elements.length) {
      const empty = document.createElement("p");
      empty.className = "ve-empty";
      empty.textContent = "Add a section to start.";
      canvas.append(empty);
    }
    documentState.elements.forEach((node) => canvas.append(renderCanvasNode(node)));
  };

  const render = () => {
    canvas.dataset.device = device;
    renderCanvasOnly();
    renderInspector();
    renderNav();
  };

  const save = async () => {
    status.textContent = "Saving…";
    const response = await fetch(`/admin/visual/${postId}/document`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ csrf_token: csrf, document: documentState }),
    });
    status.textContent = response.ok ? "Saved" : "Could not save";
  };

  catalog.forEach((widget) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "secondary";
    button.textContent = widget.label;
    button.addEventListener("click", () => addWidget(widget.id));
    widgetsEl.append(button);
  });

  document.getElementById("ve-add-section")?.addEventListener("click", () => {
    pushHistory();
    documentState.elements.push(makeSection(1));
    render();
  });
  document.getElementById("ve-add-columns")?.addEventListener("click", () => {
    pushHistory();
    documentState.elements.push(makeSection(2));
    render();
  });
  document.getElementById("ve-undo")?.addEventListener("click", () => {
    if (!undo.length) return;
    redo.push(snapshot());
    restore(undo.pop());
  });
  document.getElementById("ve-redo")?.addEventListener("click", () => {
    if (!redo.length) return;
    undo.push(snapshot());
    restore(redo.pop());
  });
  document.querySelectorAll("[data-device]").forEach((button) => {
    button.addEventListener("click", () => {
      device = button.getAttribute("data-device") || "desktop";
      render();
    });
  });
  document.getElementById("ve-save")?.addEventListener("click", save);
  document.getElementById("ve-template")?.addEventListener("click", async () => {
    const name = document.getElementById("ve-template-name");
    if (!(name instanceof HTMLInputElement) || !name.value.trim()) return;
    await fetch("/admin/visual/templates", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ csrf_token: csrf, name: name.value.trim(), kind: "page", document: documentState }),
    });
    status.textContent = "Template saved";
  });

  Promise.all([
    fetch(`/admin/visual/${postId}/document`).then((response) => response.json()),
    fetch("/admin/visual/media").then((response) => response.json()),
  ]).then(([payload, mediaItems]) => {
    documentState = payload.document || documentState;
    media = mediaItems;
    if (!documentState.elements?.length) documentState.elements = [];
    render();
  });
})();
