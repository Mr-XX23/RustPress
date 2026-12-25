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
    const next = `${wrap}${selected}${wrap}`;
    area.setRangeText(next, start, end, "end");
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
