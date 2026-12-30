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

function markdownArea() {
  const area = document.getElementById("body_markdown");
  return area instanceof HTMLTextAreaElement ? area : null;
}

document.querySelectorAll("[data-md-wrap]").forEach((button) => {
  button.addEventListener("click", () => {
    const area = markdownArea();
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
    const area = markdownArea();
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
