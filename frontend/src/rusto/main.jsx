import React from "react";
import { createRoot } from "react-dom/client";
import { Studio } from "./Studio.jsx";
import "./rusto.css";

const rootEl = document.getElementById("rusto-root");
if (rootEl) {
  const startersEl = document.getElementById("rusto-starters");
  const savedEl = document.getElementById("rusto-saved-templates");
  const iconsEl = document.getElementById("rusto-icons");
  const postTypesEl = document.getElementById("rusto-post-types");
  let widgets = [];
  let starters = [];
  let savedTemplates = [];
  let icons = [];
  let postTypes = [];
  try {
    widgets = JSON.parse(rootEl.dataset.widgets || "[]");
  } catch {
    widgets = [];
  }
  try {
    starters = JSON.parse(startersEl?.textContent || "[]");
  } catch {
    starters = [];
  }
  try {
    savedTemplates = JSON.parse(savedEl?.textContent || "[]");
  } catch {
    savedTemplates = [];
  }
  try {
    icons = JSON.parse(iconsEl?.textContent || "[]");
  } catch {
    icons = [];
  }
  try {
    postTypes = JSON.parse(postTypesEl?.textContent || "[]");
  } catch {
    postTypes = [];
  }
  createRoot(rootEl).render(
    <Studio
      config={{
        postId: rootEl.dataset.postId,
        title: rootEl.dataset.title || "Untitled",
        csrf: rootEl.dataset.csrf || "",
        backHref: rootEl.dataset.backHref || "/admin",
        previewHref: rootEl.dataset.previewHref || "/",
        docUrl: rootEl.dataset.docUrl || `/admin/visual/${rootEl.dataset.postId}/document`,
        exportUrl: rootEl.dataset.exportUrl ?? `/admin/visual/${rootEl.dataset.postId}/export`,
        previewDataUrl: rootEl.dataset.previewDataUrl || "/admin/visual/preview-data",
        widgets,
        icons,
        postTypes,
        starters,
        savedTemplates,
      }}
    />,
  );
}
