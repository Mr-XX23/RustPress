import { createRoot } from "react-dom/client";
import { Dashboard } from "./Dashboard.jsx";
import "./admin.css";

const themeMeta = document.querySelector('meta[name="color-scheme"]');
const themeButtons = document.querySelectorAll("[data-theme-toggle]");

function currentTheme() {
  return themeMeta?.content === "dark" ? "dark" : "light";
}

function applyTheme(theme) {
  if (!themeMeta) {
    return;
  }
  themeMeta.content = theme;
  document.documentElement.classList.toggle("dark", theme === "dark");
  try {
    localStorage.setItem("rustpress-theme", theme);
  } catch {
    // The theme still applies for this page when storage is blocked.
  }
  themeButtons.forEach((button) => {
    const next = theme === "dark" ? "light" : "dark";
    button.setAttribute(
      "aria-label",
      next === "dark" ? "Switch to dark theme" : "Switch to light theme",
    );
  });
}

if (themeMeta && themeButtons.length > 0) {
  applyTheme(currentTheme());
  themeButtons.forEach((button) => {
    button.addEventListener("click", () => {
      applyTheme(currentTheme() === "dark" ? "light" : "dark");
    });
  });
  window.addEventListener("storage", (event) => {
    if (event.key === "rustpress-theme") {
      applyTheme(event.newValue === "dark" ? "dark" : "light");
    }
  });
}

const adminShell = document.querySelector(".admin-shell");
const navToggle = document.querySelector("[data-nav-toggle]");
const navBackdrop = document.querySelector("[data-nav-backdrop]");
const adminNav = document.getElementById("admin-nav");
const wideNav = window.matchMedia("(min-width: 56rem)");

function setAdminNav(open) {
  if (!(adminShell instanceof HTMLElement) || !(navToggle instanceof HTMLButtonElement)) {
    return;
  }
  const next = open && !wideNav.matches;
  adminShell.classList.toggle("nav-open", next);
  navToggle.setAttribute("aria-expanded", next ? "true" : "false");
  document.body.classList.toggle("nav-locked", next);
  if (adminNav instanceof HTMLElement) {
    adminNav.inert = !wideNav.matches && !next;
  }
  if (navBackdrop instanceof HTMLButtonElement) {
    navBackdrop.tabIndex = next ? 0 : -1;
  }
}

if (adminShell && navToggle) {
  document.documentElement.classList.add("nav-ready");
  setAdminNav(false);
  navToggle.addEventListener("click", () => {
    const open = navToggle.getAttribute("aria-expanded") !== "true";
    setAdminNav(open);
    if (open && adminNav instanceof HTMLElement) {
      const first = adminNav.querySelector("a");
      if (first instanceof HTMLElement) {
        first.focus();
      }
    }
  });
  navBackdrop?.addEventListener("click", () => {
    setAdminNav(false);
    navToggle.focus();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && navToggle.getAttribute("aria-expanded") === "true") {
      setAdminNav(false);
      navToggle.focus();
    }
  });
  wideNav.addEventListener("change", () => setAdminNav(false));
}

document.querySelectorAll("[data-password-toggle]").forEach((button) => {
  button.addEventListener("click", () => {
    const input = document.getElementById(button.getAttribute("aria-controls"));
    if (!(input instanceof HTMLInputElement)) {
      return;
    }
    const show = input.type === "password";
    input.type = show ? "text" : "password";
    button.setAttribute("aria-pressed", show ? "true" : "false");
    button.textContent = show ? "Hide" : "Show";
  });
});

function markdownArea(button) {
  const targetId = button?.getAttribute("data-md-target") || "body_markdown";
  const area = document.getElementById(targetId);
  return area instanceof HTMLTextAreaElement ? area : null;
}

document.querySelectorAll("[data-md-wrap]").forEach((button) => {
  button.addEventListener("click", () => {
    const area = markdownArea(button);
    if (!area) {
      return;
    }
    const wrap = button.getAttribute("data-md-wrap") || "";
    const start = area.selectionStart ?? 0;
    const end = area.selectionEnd ?? area.value.length;
    const selected = area.value.slice(start, end) || "text";
    area.setRangeText(`${wrap}${selected}${wrap}`, start, end, "end");
    area.focus();
    area.setSelectionRange(start + wrap.length, start + wrap.length + selected.length);
  });
});

document.querySelectorAll("[data-md-prefix]").forEach((button) => {
  button.addEventListener("click", () => {
    const area = markdownArea(button);
    if (!area) {
      return;
    }
    const prefix = button.getAttribute("data-md-prefix") || "";
    const start = area.selectionStart ?? area.value.length;
    const lineStart = area.value.lastIndexOf("\n", start - 1) + 1;
    const line = area.value.slice(lineStart, start);
    const indent = line.match(/^\s*/)?.[0] ?? "";
    area.setRangeText(`${indent}${prefix}`, lineStart, lineStart, "end");
    area.focus();
  });
});

document.querySelectorAll("[data-insert-markdown]").forEach((button) => {
  button.addEventListener("click", () => {
    const area = document.getElementById("body_markdown");
    if (!(area instanceof HTMLTextAreaElement)) {
      return;
    }
    const snippet = button.getAttribute("data-insert-markdown") || "";
    const start = area.selectionStart ?? area.value.length;
    const end = area.selectionEnd ?? area.value.length;
    area.setRangeText(`\n${snippet}\n`, start, end, "end");
    area.focus();
  });
});

const autosaveForm = document.querySelector("form[data-autosave-url]");
if (autosaveForm instanceof HTMLFormElement) {
  const url = autosaveForm.getAttribute("data-autosave-url");
  const statusEl = autosaveForm.querySelector("[data-autosave-status]");
  const titleEl = document.getElementById("title");
  const bodyEl = document.getElementById("body_markdown");
  const excerptEl = document.getElementById("excerpt");
  const csrfEl = autosaveForm.querySelector('input[name="csrf_token"]');
  let dirty = false;
  let timer = null;
  let inflight = false;

  const runAutosave = async () => {
    if (!dirty || inflight || !url || !(csrfEl instanceof HTMLInputElement)) {
      return;
    }
    inflight = true;
    dirty = false;
    if (statusEl) {
      statusEl.textContent = "Autosaving…";
    }
    try {
      const params = new URLSearchParams();
      params.set("csrf_token", csrfEl.value);
      params.set("title", titleEl instanceof HTMLInputElement ? titleEl.value : "");
      params.set("body_markdown", bodyEl instanceof HTMLTextAreaElement ? bodyEl.value : "");
      params.set("excerpt", excerptEl instanceof HTMLTextAreaElement ? excerptEl.value : "");
      const resp = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        body: params.toString(),
      });
      if (resp.ok) {
        const data = await resp.json();
        const time = typeof data.saved_at === "string" ? data.saved_at.slice(11, 19) : "";
        if (statusEl) {
          statusEl.textContent = time ? `Autosaved at ${time} UTC` : "Autosaved";
        }
      } else if (statusEl) {
        statusEl.textContent = "Autosave failed";
      }
    } catch {
      if (statusEl) {
        statusEl.textContent = "Autosave failed";
      }
    } finally {
      inflight = false;
    }
  };

  const markDirty = () => {
    dirty = true;
    if (timer) {
      clearTimeout(timer);
    }
    timer = setTimeout(runAutosave, 3000);
  };

  [titleEl, bodyEl, excerptEl].forEach((el) => {
    el?.addEventListener("input", markDirty);
  });

  setInterval(() => {
    if (dirty) {
      runAutosave();
    }
  }, 15000);

  const restoreBtn = document.querySelector("[data-restore-autosave]");
  restoreBtn?.addEventListener("click", () => {
    const savedTitle = document.getElementById("autosave-title");
    const savedBody = document.getElementById("autosave-body");
    const savedExcerpt = document.getElementById("autosave-excerpt");
    if (titleEl instanceof HTMLInputElement && savedTitle instanceof HTMLTextAreaElement) {
      titleEl.value = savedTitle.value;
    }
    if (bodyEl instanceof HTMLTextAreaElement && savedBody instanceof HTMLTextAreaElement) {
      bodyEl.value = savedBody.value;
    }
    if (excerptEl instanceof HTMLTextAreaElement && savedExcerpt instanceof HTMLTextAreaElement) {
      excerptEl.value = savedExcerpt.value;
    }
    document.querySelector("[data-autosave-banner]")?.remove();
    if (statusEl) {
      statusEl.textContent = "Restored autosave. Click Save to apply.";
    }
  });
}

const dashboardRoot = document.getElementById("dashboard-root");
const dashboardData = document.getElementById("dashboard-data");
if (dashboardRoot && dashboardData) {
  try {
    const data = JSON.parse(dashboardData.textContent || "{}");
    createRoot(dashboardRoot).render(<Dashboard data={data} />);
  } catch {
    // The server-rendered dashboard stays visible when the payload cannot be read.
  }
}

// CPT Featured Image & Custom Media Field Visual Picker (+ Inline Upload)
const mediaDialog = document.getElementById("cpt-media-dialog");
if (mediaDialog instanceof HTMLDialogElement) {
  let activeTargetId = "";
  let activeMode = "url";
  const grid = document.getElementById("cpt-media-picker-grid");
  const uploadInput = document.getElementById("cpt-media-upload-file");
  const uploadBtn = document.getElementById("cpt-media-upload-btn");
  const uploadStatus = document.getElementById("cpt-media-upload-status");

  const applySelection = (id, url, previewUrl) => {
    const input = document.getElementById(activeTargetId);
    if (input instanceof HTMLInputElement) {
      input.value = activeMode === "id" ? String(id) : url;
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (activeMode === "id") {
      const preview = document.querySelector("[data-featured-preview]");
      const clearBtn = document.querySelector(`[data-clear-media="${activeTargetId}"]`);
      if (preview instanceof HTMLImageElement) {
        preview.src = previewUrl || url;
        preview.hidden = false;
      }
      if (clearBtn instanceof HTMLElement) clearBtn.hidden = false;
    } else {
      const preview = document.querySelector(`[data-field-preview="${activeTargetId}"]`);
      if (preview instanceof HTMLImageElement) {
        preview.src = previewUrl || url;
        preview.hidden = !url;
      }
    }
    mediaDialog.close();
  };

  document.querySelectorAll("[data-open-media-picker]").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeTargetId = btn.getAttribute("data-open-media-picker") || "";
      activeMode = btn.getAttribute("data-picker-mode") || "url";
      if (uploadStatus) uploadStatus.textContent = "";
      if (!mediaDialog.open) mediaDialog.showModal();
    });
  });

  document.querySelectorAll("[data-close-media-picker]").forEach((btn) => {
    btn.addEventListener("click", () => mediaDialog.close());
  });

  document.querySelectorAll("[data-clear-media]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const targetId = btn.getAttribute("data-clear-media") || "";
      const input = document.getElementById(targetId);
      if (input instanceof HTMLInputElement) input.value = "";
      const preview = document.querySelector("[data-featured-preview]");
      if (preview instanceof HTMLImageElement) {
        preview.src = "";
        preview.hidden = true;
      }
      if (btn instanceof HTMLElement) btn.hidden = true;
    });
  });

  grid?.addEventListener("click", (event) => {
    const opt = event.target instanceof Element ? event.target.closest("[data-pick-url]") : null;
    if (!opt) return;
    applySelection(
      opt.getAttribute("data-pick-id") || "",
      opt.getAttribute("data-pick-url") || "",
      opt.getAttribute("data-pick-preview") || "",
    );
  });

  uploadBtn?.addEventListener("click", async () => {
    if (!(uploadInput instanceof HTMLInputElement) || !uploadInput.files?.length) {
      if (uploadStatus) uploadStatus.textContent = "Choose a file first.";
      return;
    }
    const fd = new FormData();
    fd.append("csrf_token", mediaDialog.getAttribute("data-csrf") || "");
    fd.append("file", uploadInput.files[0]);
    if (uploadStatus) uploadStatus.textContent = "Uploading…";
    uploadBtn.setAttribute("disabled", "true");
    try {
      const res = await fetch("/admin/media/json", { method: "POST", body: fd });
      const data = await res.json();
      if (!res.ok) throw new Error(data.error || "Upload failed");
      if (grid) {
        const tile = document.createElement("button");
        tile.type = "button";
        tile.className = "cpt-media-option";
        tile.setAttribute("data-pick-id", String(data.id));
        tile.setAttribute("data-pick-url", data.url);
        tile.setAttribute("data-pick-preview", data.preview_url || data.url);
        const img = document.createElement("img");
        img.src = data.preview_url || data.url;
        img.alt = data.name || "";
        const label = document.createElement("span");
        label.textContent = data.name || "Uploaded";
        tile.append(img, label);
        grid.prepend(tile);
      }
      uploadInput.value = "";
      if (uploadStatus) uploadStatus.textContent = "";
      applySelection(data.id, data.url, data.preview_url || data.url);
    } catch (err) {
      if (uploadStatus) uploadStatus.textContent = err instanceof Error ? err.message : "Upload failed.";
    } finally {
      uploadBtn.removeAttribute("disabled");
    }
  });
}

// Live SEO & Social Card Preview on Post/Page/CPT Editors
const seoPanel = document.querySelector("[data-seo-panel]");
if (seoPanel) {
  const titleSrc = document.getElementById("title");
  const slugSrc = document.getElementById("slug");
  const excerptSrc = document.getElementById("excerpt");
  const seoTitle = document.getElementById("seo_title");
  const seoDesc = document.getElementById("seo_description");
  const seoOg = document.getElementById("seo_og_image");
  const prevUrl = seoPanel.querySelector("[data-seo-prev-url]");
  const prevTitle = seoPanel.querySelector("[data-seo-prev-title]");
  const prevDesc = seoPanel.querySelector("[data-seo-prev-desc]");
  const prevImg = seoPanel.querySelector("[data-seo-prev-img]");
  const descCount = seoPanel.querySelector("[data-seo-desc-count]");

  const syncSeoPreview = () => {
    const t =
      (seoTitle instanceof HTMLInputElement && seoTitle.value.trim()) ||
      (titleSrc instanceof HTMLInputElement && titleSrc.value.trim()) ||
      "Untitled Page";
    const d =
      (seoDesc instanceof HTMLTextAreaElement && seoDesc.value.trim()) ||
      (excerptSrc instanceof HTMLTextAreaElement && excerptSrc.value.trim()) ||
      "Search engine snippet preview updates live as you type.";
    const s = slugSrc instanceof HTMLInputElement && slugSrc.value.trim() ? `/${slugSrc.value.trim()}` : "/";
    const og = seoOg instanceof HTMLInputElement ? seoOg.value.trim() : "";
    if (prevTitle) prevTitle.textContent = t;
    if (prevDesc) prevDesc.textContent = d.slice(0, 160);
    if (prevUrl) prevUrl.textContent = s;
    if (descCount && seoDesc instanceof HTMLTextAreaElement) {
      const len = seoDesc.value.trim().length;
      descCount.textContent = len ? `(${len}/160 chars)` : "(0/160 chars)";
    }
    if (prevImg instanceof HTMLImageElement) {
      if (og) {
        prevImg.src = og;
        prevImg.hidden = false;
      } else {
        prevImg.hidden = true;
      }
    }
  };

  [titleSrc, slugSrc, excerptSrc, seoTitle, seoDesc, seoOg].forEach((el) => {
    el?.addEventListener("input", syncSeoPreview);
  });
  syncSeoPreview();
}

// =========================================================================
// Modern Admin Modals, Confirmation Dialog, Bulk Selection & Row Action Menus
// =========================================================================

// Light-dismiss fallback when <dialog closedby="any"> is unsupported
if (!("closedBy" in HTMLDialogElement.prototype)) {
  const outside = (e, dlg) => {
    const r = dlg.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  };
  document.querySelectorAll('dialog[closedby="any"]').forEach((dlg) => {
    let pressedOutside = false;
    dlg.addEventListener("pointerdown", (e) => {
      pressedOutside = outside(e, dlg);
    });
    dlg.addEventListener("pointerup", (e) => {
      if (pressedOutside && outside(e, dlg)) dlg.close();
    });
  });
}

// Close buttons inside any admin <dialog>
document.addEventListener("click", (e) => {
  const btn = e.target instanceof Element ? e.target.closest("[data-close-modal]") : null;
  if (!btn) return;
  const dlg = btn.closest("dialog");
  if (dlg instanceof HTMLDialogElement && dlg.open) dlg.close();
});

// New Post Modal (delegated so both Dashboard React & Askama triggers work)
const newPostModal = document.getElementById("new-post-modal");
if (newPostModal instanceof HTMLDialogElement) {
  document.addEventListener("click", (e) => {
    const trigger =
      e.target instanceof Element ? e.target.closest("[data-open-new-post-modal]") : null;
    if (!trigger) return;
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    e.preventDefault();
    if (!newPostModal.open) {
      newPostModal.showModal();
      const titleInput = document.getElementById("modal-post-title");
      if (titleInput instanceof HTMLInputElement) titleInput.focus();
    }
  });
}

// Shared Destructive Confirmation Dialog
const confirmDialog = document.getElementById("admin-confirm-dialog");
const confirmTitle = document.getElementById("admin-confirm-title");
const confirmMsg = document.getElementById("admin-confirm-message");
const confirmOkBtn = confirmDialog?.querySelector("[data-confirm-ok]");
const confirmCancelBtn = confirmDialog?.querySelector("[data-confirm-cancel]");
let pendingConfirmAction = null;

function openConfirm({ title = "Confirm permanent delete", message, okLabel = "Delete permanently", onConfirm }) {
  if (!(confirmDialog instanceof HTMLDialogElement)) {
    if (window.confirm(message)) onConfirm();
    return;
  }
  if (confirmTitle) confirmTitle.textContent = title;
  if (confirmMsg) confirmMsg.textContent = message;
  if (confirmOkBtn) confirmOkBtn.textContent = okLabel;
  pendingConfirmAction = onConfirm;
  if (!confirmDialog.open) confirmDialog.showModal();
  if (confirmCancelBtn instanceof HTMLElement) confirmCancelBtn.focus();
}

confirmCancelBtn?.addEventListener("click", () => {
  pendingConfirmAction = null;
  if (confirmDialog instanceof HTMLDialogElement) confirmDialog.close();
});

confirmOkBtn?.addEventListener("click", () => {
  const fn = pendingConfirmAction;
  pendingConfirmAction = null;
  if (confirmDialog instanceof HTMLDialogElement) confirmDialog.close();
  fn?.();
});

confirmDialog?.addEventListener("close", () => {
  pendingConfirmAction = null;
});

document.addEventListener("submit", (e) => {
  const form = e.target;
  if (!(form instanceof HTMLFormElement)) return;
  if (e.submitter instanceof HTMLElement && e.submitter.hasAttribute("formaction")) return;
  const msg = form.getAttribute("data-confirm-form");
  if (!msg || form.dataset.confirmed === "1") return;
  e.preventDefault();
  const pop = form.closest("[popover]");
  if (pop instanceof HTMLElement && typeof pop.hidePopover === "function") {
    try {
      pop.hidePopover();
    } catch {
      // ignore if already hidden
    }
  }
  openConfirm({
    title: "Confirm delete",
    message: msg,
    okLabel: "Delete",
    onConfirm: () => {
      form.dataset.confirmed = "1";
      form.submit();
    },
  });
});

// Contextual Bulk Selection Bar + Select All + Edge-case Handling
const bulkForm = document.querySelector("[data-bulk-bar]");
if (bulkForm instanceof HTMLFormElement) {
  const selectAll = document.querySelector("[data-select-all]");
  const rowBoxes = [...document.querySelectorAll("[data-row-checkbox]")];
  const countEl = bulkForm.querySelector("[data-bulk-count]");
  const clearBtn = bulkForm.querySelector("[data-bulk-clear]");
  const deleteBtn = bulkForm.querySelector("[data-bulk-delete]");
  const actionInput = bulkForm.querySelector("[data-bulk-action-input]");
  const noun = bulkForm.getAttribute("data-bulk-noun") || "items";

  const selectedBoxes = () => rowBoxes.filter((cb) => cb instanceof HTMLInputElement && cb.checked);

  const syncBulk = () => {
    const count = selectedBoxes().length;
    bulkForm.hidden = count === 0;
    if (countEl) {
      countEl.textContent = `${count} selected`;
    }
    if (selectAll instanceof HTMLInputElement) {
      selectAll.checked = rowBoxes.length > 0 && count === rowBoxes.length;
      selectAll.indeterminate = count > 0 && count < rowBoxes.length;
    }
  };

  if (selectAll instanceof HTMLInputElement) {
    selectAll.addEventListener("change", () => {
      rowBoxes.forEach((cb) => {
        if (cb instanceof HTMLInputElement) cb.checked = selectAll.checked;
      });
      syncBulk();
    });
  }

  rowBoxes.forEach((cb) => cb.addEventListener("change", syncBulk));

  clearBtn?.addEventListener("click", () => {
    rowBoxes.forEach((cb) => {
      if (cb instanceof HTMLInputElement) cb.checked = false;
    });
    syncBulk();
  });

  bulkForm.addEventListener("submit", (e) => {
    if (selectedBoxes().length === 0) {
      e.preventDefault();
      syncBulk();
    }
  });

  deleteBtn?.addEventListener("click", () => {
    const count = selectedBoxes().length;
    if (count === 0) return;
    openConfirm({
      title: "Delete permanently?",
      message: `Permanently delete ${count} selected ${noun}? This action cannot be undone.`,
      okLabel: `Delete ${count} permanently`,
      onConfirm: () => {
        if (actionInput instanceof HTMLInputElement) actionInput.value = "delete";
        bulkForm.submit();
      },
    });
  });

  syncBulk();
}

// Row Overflow Popover Menus (Invoker + Anchor Positioning + Focusgroup fallbacks)
const supportsInvoker = "commandForElement" in HTMLButtonElement.prototype;
const supportsAnchor = typeof CSS !== "undefined" && CSS.supports("position-area: block-end");

document.querySelectorAll("[data-row-menu-trigger]").forEach((trigger) => {
  const menuId = trigger.getAttribute("data-row-menu-trigger");
  const popover = menuId ? document.getElementById(menuId) : null;
  if (!(trigger instanceof HTMLButtonElement) || !(popover instanceof HTMLElement)) return;

  if (!supportsInvoker) {
    trigger.addEventListener("click", () => {
      if (typeof popover.togglePopover === "function") {
        popover.togglePopover();
      } else {
        popover.classList.toggle("is-open-fallback");
      }
    });
  }

  popover.addEventListener("toggle", (ev) => {
    const open = ev.newState === "open";
    trigger.setAttribute("aria-expanded", open ? "true" : "false");
    if (open && !supportsAnchor) {
      const rect = trigger.getBoundingClientRect();
      const menuWidth = popover.offsetWidth || 190;
      const menuHeight = popover.offsetHeight || 140;
      const left = Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth));
      const spaceBelow = window.innerHeight - rect.bottom;
      const top =
        spaceBelow >= menuHeight + 8
          ? rect.bottom + 6
          : Math.max(8, rect.top - menuHeight - 6);
      popover.style.left = `${left}px`;
      popover.style.top = `${top}px`;
    }
  });
});

if (!("focusGroup" in HTMLElement.prototype)) {
  document.querySelectorAll('[focusgroup~="menu"]').forEach((group) => {
    group.setAttribute("role", "menu");
    group.querySelectorAll("button, a").forEach((item) => {
      if (!item.getAttribute("role")) item.setAttribute("role", "menuitem");
    });
    group.addEventListener("keydown", (event) => {
      if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
      const items = [...group.querySelectorAll("button:not(:disabled), a")];
      if (!items.length) return;
      const current = items.indexOf(document.activeElement);
      const next =
        event.key === "Home"
          ? 0
          : event.key === "End"
            ? items.length - 1
            : (current + (event.key === "ArrowUp" ? -1 : 1) + items.length) % items.length;
      event.preventDefault();
      items[next]?.focus({ preventScroll: true });
    });
  });
}

// Quick Edit Modal (opened from Row Overflow Menu)
const quickEditModal = document.getElementById("quick-edit-modal");
const quickEditForm = document.getElementById("quick-edit-form");
if (quickEditModal instanceof HTMLDialogElement && quickEditForm instanceof HTMLFormElement) {
  document.addEventListener("click", (e) => {
    const btn = e.target instanceof Element ? e.target.closest("[data-open-quick-edit]") : null;
    if (!btn) return;
    const pop = btn.closest("[popover]");
    if (pop instanceof HTMLElement && typeof pop.hidePopover === "function") {
      try {
        pop.hidePopover();
      } catch {
        // ignore
      }
    }
    quickEditForm.action = btn.getAttribute("data-qe-action") || "";
    const titleEl = document.getElementById("qe-title");
    const slugEl = document.getElementById("qe-slug");
    const statusEl = document.getElementById("qe-status");
    if (titleEl instanceof HTMLInputElement) titleEl.value = btn.getAttribute("data-qe-title") || "";
    if (slugEl instanceof HTMLInputElement) slugEl.value = btn.getAttribute("data-qe-slug") || "";
    if (statusEl instanceof HTMLSelectElement) {
      statusEl.value = btn.getAttribute("data-qe-status") || "draft";
    }
    if (!quickEditModal.open) quickEditModal.showModal();
    if (titleEl instanceof HTMLInputElement) titleEl.focus();
  });
}

// Categories & Tags Add / Edit Modal
const termModal = document.getElementById("term-modal");
const termForm = document.getElementById("term-modal-form");
const termTitle = document.getElementById("term-modal-title");
const termSubmit = document.getElementById("term-modal-submit");
const termNameInput = document.getElementById("term-name");
const termSlugInput = document.getElementById("term-slug");
if (termModal instanceof HTMLDialogElement && termForm instanceof HTMLFormElement) {
  if (termModal.getAttribute("data-auto-open") === "1" && !termModal.open) {
    termModal.showModal();
  }
  document.querySelectorAll("[data-open-term-modal]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const base = btn.getAttribute("data-term-base") || "/admin/categories";
      const singular = btn.getAttribute("data-term-singular") || "category";
      termForm.action = base;
      if (termTitle) termTitle.textContent = `Add new ${singular}`;
      if (termSubmit) termSubmit.textContent = `Add ${singular}`;
      if (termNameInput instanceof HTMLInputElement) termNameInput.value = "";
      if (termSlugInput instanceof HTMLInputElement) termSlugInput.value = "";
      if (!termModal.open) termModal.showModal();
      if (termNameInput instanceof HTMLInputElement) termNameInput.focus();
    });
  });

  document.querySelectorAll("[data-edit-term]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const action = btn.getAttribute("data-term-action") || "";
      const singular = btn.getAttribute("data-term-singular") || "category";
      termForm.action = action;
      if (termTitle) termTitle.textContent = `Edit ${singular}`;
      if (termSubmit) termSubmit.textContent = `Save ${singular}`;
      if (termNameInput instanceof HTMLInputElement) {
        termNameInput.value = btn.getAttribute("data-term-name") || "";
      }
      if (termSlugInput instanceof HTMLInputElement) {
        termSlugInput.value = btn.getAttribute("data-term-slug") || "";
      }
      if (!termModal.open) termModal.showModal();
      if (termNameInput instanceof HTMLInputElement) termNameInput.focus();
    });
  });
}

// Generic [data-open-dialog="<id>"] modal trigger + [data-auto-open="1"]
document.querySelectorAll('dialog[data-auto-open="1"]').forEach((dlg) => {
  if (dlg instanceof HTMLDialogElement && !dlg.open) dlg.showModal();
});

document.addEventListener("click", (e) => {
  const trigger = e.target instanceof Element ? e.target.closest("[data-open-dialog]") : null;
  if (!trigger) return;
  const id = trigger.getAttribute("data-open-dialog") || "";
  const dlg = id ? document.getElementById(id) : null;
  if (dlg instanceof HTMLDialogElement && !dlg.open) {
    dlg.showModal();
    const first = dlg.querySelector("[autofocus], input:not([type='hidden']), select, textarea");
    if (first instanceof HTMLElement) first.focus();
  }
});

// Copy-to-clipboard buttons ([data-copy-text])
document.addEventListener("click", async (e) => {
  const btn = e.target instanceof Element ? e.target.closest("[data-copy-text]") : null;
  if (!btn) return;
  const text = btn.getAttribute("data-copy-text") || "";
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    const prevTip = btn.getAttribute("data-tooltip");
    if (prevTip) {
      btn.setAttribute("data-tooltip", "Copied!");
      setTimeout(() => btn.setAttribute("data-tooltip", prevTip), 1400);
    } else {
      const prevText = btn.textContent;
      btn.textContent = "Copied!";
      setTimeout(() => {
        btn.textContent = prevText;
      }, 1400);
    }
  } catch {
    // ignore clipboard restrictions
  }
});

// Format human-readable file sizes on Media cards
document.querySelectorAll("[data-format-bytes]").forEach((el) => {
  const raw = Number(el.getAttribute("data-format-bytes") || "0");
  if (!Number.isFinite(raw) || raw <= 0) return;
  const fmt =
    raw >= 1024 * 1024
      ? `${(raw / (1024 * 1024)).toFixed(1)} MB`
      : raw >= 1024
        ? `${Math.round(raw / 1024)} KB`
        : `${raw} B`;
  const mime = (el.textContent || "").split("·")[0]?.trim() || "";
  el.textContent = mime ? `${mime.replace(/^image\//, "").toUpperCase()} · ${fmt}` : fmt;
});

// Media Detail & Edit Modal
const mediaDetailModal = document.getElementById("media-detail-modal");
const mediaDetailForm = document.getElementById("media-detail-form");
if (mediaDetailModal instanceof HTMLDialogElement && mediaDetailForm instanceof HTMLFormElement) {
  const imgWrap = document.getElementById("media-detail-preview-wrap");
  const imgEl = document.getElementById("media-detail-img");
  const metaEl = document.getElementById("media-detail-meta");
  const nameEl = document.getElementById("media-detail-name");
  const altEl = document.getElementById("media-detail-alt");
  const urlEl = document.getElementById("media-detail-url");
  const mdEl = document.getElementById("media-detail-md");
  const openEl = document.getElementById("media-detail-open");
  const copyUrlBtn = document.getElementById("media-detail-copy-url");
  const copyMdBtn = document.getElementById("media-detail-copy-md");

  document.addEventListener("click", (e) => {
    const btn = e.target instanceof Element ? e.target.closest("[data-open-media-detail]") : null;
    if (!btn) return;
    mediaDetailForm.action = btn.getAttribute("data-media-action") || "";
    const url = btn.getAttribute("data-media-url") || "";
    const preview = btn.getAttribute("data-media-preview") || url;
    const isImg = btn.getAttribute("data-media-is-image") === "1";
    const bytes = Number(btn.getAttribute("data-media-bytes") || "0");
    const sizeText =
      bytes >= 1024 * 1024
        ? `${(bytes / (1024 * 1024)).toFixed(1)} MB`
        : bytes >= 1024
          ? `${Math.round(bytes / 1024)} KB`
          : `${bytes} B`;
    if (metaEl) metaEl.textContent = `${btn.getAttribute("data-media-mime") || ""} · ${sizeText}`;
    if (imgWrap) imgWrap.hidden = !isImg;
    if (imgEl instanceof HTMLImageElement) {
      imgEl.src = isImg ? preview : "";
      imgEl.alt = btn.getAttribute("data-media-alt") || "";
    }
    if (nameEl instanceof HTMLInputElement) nameEl.value = btn.getAttribute("data-media-name") || "";
    if (altEl instanceof HTMLInputElement) altEl.value = btn.getAttribute("data-media-alt") || "";
    if (urlEl instanceof HTMLInputElement) urlEl.value = url;
    if (mdEl instanceof HTMLInputElement) mdEl.value = btn.getAttribute("data-media-markdown") || "";
    if (openEl instanceof HTMLAnchorElement) openEl.href = url;
    if (copyUrlBtn) copyUrlBtn.setAttribute("data-copy-text", url);
    if (copyMdBtn) copyMdBtn.setAttribute("data-copy-text", btn.getAttribute("data-media-markdown") || "");
    if (!mediaDetailModal.open) mediaDetailModal.showModal();
  });
}

// Types: Quick "+ Add field" button pre-selects the clicked type
document.addEventListener("click", (e) => {
  const btn = e.target instanceof Element ? e.target.closest("[data-add-field-for]") : null;
  if (!btn) return;
  const slug = btn.getAttribute("data-add-field-for") || "";
  const modal = document.getElementById("field-add-modal");
  const select = document.getElementById("field_type");
  if (select instanceof HTMLSelectElement && slug) select.value = slug;
  if (modal instanceof HTMLDialogElement && !modal.open) {
    modal.showModal();
    const labelInput = document.getElementById("field_label");
    if (labelInput instanceof HTMLInputElement) labelInput.focus();
  }
});

// Users: Delete User Modal with Reassign Dropdown
const userDelModal = document.getElementById("user-delete-modal");
const userDelForm = document.getElementById("user-delete-form");
const userDelDesc = document.getElementById("user-delete-desc");
const userDelSelect = document.getElementById("user-delete-reassign");
if (userDelModal instanceof HTMLDialogElement && userDelForm instanceof HTMLFormElement) {
  document.addEventListener("click", (e) => {
    const btn = e.target instanceof Element ? e.target.closest("[data-delete-user]") : null;
    if (!btn) return;
    const uid = btn.getAttribute("data-user-id") || "";
    const login = btn.getAttribute("data-user-login") || "this user";
    userDelForm.action = `/admin/users/${uid}/delete`;
    if (userDelDesc) {
      userDelDesc.textContent = `Delete "${login}"? Optionally reassign their posts to another account.`;
    }
    if (userDelSelect instanceof HTMLSelectElement) {
      userDelSelect.value = "0";
      [...userDelSelect.options].forEach((opt) => {
        opt.hidden = opt.getAttribute("data-option-uid") === uid;
      });
    }
    if (!userDelModal.open) userDelModal.showModal();
  });
}

// Comments: Reply Modal
const replyModal = document.getElementById("comment-reply-modal");
const replyForm = document.getElementById("comment-reply-form");
const replyAuthor = document.getElementById("reply-modal-author");
const replyBody = document.getElementById("reply-modal-body");
if (replyModal instanceof HTMLDialogElement && replyForm instanceof HTMLFormElement) {
  document.addEventListener("click", (e) => {
    const btn = e.target instanceof Element ? e.target.closest("[data-reply-comment]") : null;
    if (!btn) return;
    replyForm.action = btn.getAttribute("data-reply-action") || "";
    if (replyAuthor) replyAuthor.textContent = `Replying to ${btn.getAttribute("data-reply-author") || "commenter"}`;
    if (replyBody instanceof HTMLTextAreaElement) replyBody.value = "";
    if (!replyModal.open) replyModal.showModal();
    if (replyBody instanceof HTMLTextAreaElement) replyBody.focus();
  });
}

// Theme Customizer: Synchronized Color Swatch <-> Hex Input
document.querySelectorAll("[data-color-for]").forEach((swatch) => {
  if (!(swatch instanceof HTMLInputElement)) return;
  const target = document.getElementById(swatch.getAttribute("data-color-for") || "");
  if (!(target instanceof HTMLInputElement)) return;
  swatch.addEventListener("input", () => {
    target.value = swatch.value;
  });
  target.addEventListener("input", () => {
    if (/^#[0-9a-fA-F]{6}$/.test(target.value.trim())) {
      swatch.value = target.value.trim();
    }
  });
});

// First-Time Setup: SQLite vs PostgreSQL Toggle + Live Connection Test
const setupForm = document.querySelector("[data-setup-form]");
if (setupForm) {
  const pgField = setupForm.querySelector("[data-pg-url-field]");
  const pgInput = document.getElementById("postgres_url");
  const testBtn = setupForm.querySelector("[data-setup-test-pg]");
  const testStatus = setupForm.querySelector("[data-setup-test-status]");
  const syncDbChoice = () => {
    const selected = setupForm.querySelector('input[name="db_engine"]:checked');
    const isPg = selected instanceof HTMLInputElement && selected.value === "postgres";
    if (pgField instanceof HTMLElement) pgField.hidden = !isPg;
    if (pgInput instanceof HTMLInputElement) pgInput.required = isPg;
  };
  setupForm.querySelectorAll("[data-db-choice]").forEach((radio) => {
    radio.addEventListener("change", syncDbChoice);
  });
  syncDbChoice();

  testBtn?.addEventListener("click", async () => {
    const url = pgInput instanceof HTMLInputElement ? pgInput.value.trim() : "";
    if (!url) {
      if (testStatus) testStatus.textContent = "Enter a PostgreSQL URL first.";
      return;
    }
    if (testStatus) testStatus.textContent = "Testing connection…";
    try {
      const res = await fetch("/setup/test-db", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ postgres_url: url }),
      });
      const data = await res.json().catch(() => ({}));
      if (testStatus) {
        testStatus.textContent = res.ok
          ? data.message || "Connected!"
          : data.error || "Connection failed.";
      }
    } catch {
      if (testStatus) testStatus.textContent = "Connection test failed.";
    }
  });
}
