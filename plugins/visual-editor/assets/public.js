document.querySelectorAll("[data-tabs]").forEach((tabs) => {
  const buttons = [...tabs.querySelectorAll('[role="tab"]')];
  buttons.forEach((button) => {
    button.addEventListener("click", () => {
      buttons.forEach((other) => {
        const selected = other === button;
        other.setAttribute("aria-selected", selected ? "true" : "false");
        const panel = document.getElementById(other.getAttribute("aria-controls") || "");
        if (panel) panel.hidden = !selected;
      });
    });
  });
});

document.querySelectorAll("[data-slides]").forEach((slides) => {
  const items = [...slides.querySelectorAll(".ve-slide")];
  let index = 0;
  const show = (next) => {
    if (!items.length) return;
    index = (next + items.length) % items.length;
    items.forEach((item, itemIndex) => {
      item.hidden = itemIndex !== index;
    });
  };
  slides.querySelector("[data-slide-prev]")?.addEventListener("click", () => show(index - 1));
  slides.querySelector("[data-slide-next]")?.addEventListener("click", () => show(index + 1));
});

document.querySelectorAll("[data-counter]").forEach((node) => {
  const target = Number(node.getAttribute("data-counter") || "0");
  const value = node.querySelector("span");
  if (!value || !Number.isFinite(target)) return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    value.textContent = String(target);
    return;
  }
  const started = performance.now();
  const tick = (now) => {
    const progress = Math.min(1, (now - started) / 800);
    value.textContent = String(Math.round(target * progress));
    if (progress < 1) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
});

document.querySelectorAll("[data-countdown]").forEach((node) => {
  const when = Date.parse(node.getAttribute("data-countdown") || "");
  if (!Number.isFinite(when)) return;
  const tick = () => {
    const left = Math.max(0, when - Date.now());
    const hours = Math.floor(left / 3600000);
    const minutes = Math.floor((left % 3600000) / 60000);
    const seconds = Math.floor((left % 60000) / 1000);
    node.textContent = `${hours}h ${minutes}m ${seconds}s`;
  };
  tick();
  setInterval(tick, 1000);
});

document.querySelectorAll("dialog.ve-popup").forEach((dialog) => {
  if (!(dialog instanceof HTMLDialogElement)) return;
  const trigger = dialog.getAttribute("data-trigger") || "load";
  const delay = Number(dialog.getAttribute("data-delay") || "0");
  const open = () => {
    if (!dialog.open) dialog.showModal();
  };
  if (trigger === "load") {
    setTimeout(open, Math.max(0, delay) * 1000);
  } else if (trigger === "scroll") {
    const onScroll = () => {
      if (window.scrollY > 240) {
        open();
        window.removeEventListener("scroll", onScroll);
      }
    };
    window.addEventListener("scroll", onScroll, { passive: true });
  } else if (trigger === "exit") {
    document.addEventListener("mouseout", (event) => {
      if (event.clientY <= 0) open();
    });
  } else if (trigger === "click") {
    const selector = dialog.getAttribute("data-selector") || "";
    if (selector) {
      document.querySelectorAll(selector).forEach((node) => node.addEventListener("click", open));
    }
  }
});
