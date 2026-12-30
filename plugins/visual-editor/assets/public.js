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

const syncCardVisibility = (container) => {
  if (!container) return;
  const cards = [...container.children].filter(
    (el) => !el.classList.contains("ve-search-empty") && !el.classList.contains("ve-empty-collection"),
  );
  let visibleCount = 0;
  cards.forEach((card) => {
    const hidden = card.dataset.searchHidden === "1" || card.dataset.chipHidden === "1";
    card.hidden = hidden;
    if (!hidden) {
      visibleCount++;
      if (card.classList.contains("ru-scroll-reveal")) {
        card.classList.add("ru-in-view");
      }
    }
  });
  let empty = container.querySelector(":scope > .ve-search-empty");
  if (cards.length > 0 && visibleCount === 0) {
    if (!empty) {
      empty = document.createElement("p");
      empty.className = "ve-search-empty";
      empty.textContent = "No matching items.";
      container.appendChild(empty);
    }
    empty.hidden = false;
  } else if (empty) {
    empty.hidden = true;
  }
};

const resolveChipTarget = (group) => {
  const explicit = (group.getAttribute("data-filter-target") || "").trim();
  if (explicit) {
    return (
      document.querySelector(`[data-ve="${CSS.escape(explicit)}"]`) ||
      document.getElementById(explicit)
    );
  }
  const widget = group.closest(".ve-widget");
  if (widget?.nextElementSibling?.classList.contains("ve-container")) {
    return widget.nextElementSibling;
  }
  const parentBox = widget?.closest(".ve-container");
  if (parentBox?.nextElementSibling?.classList.contains("ve-container")) {
    return parentBox.nextElementSibling;
  }
  return null;
};

document.querySelectorAll("[data-filter-chips]").forEach((group) => {
  const buttons = [...group.querySelectorAll(".ve-filter-chip")];
  buttons.forEach((btn) => {
    btn.addEventListener("click", () => {
      const targetList = resolveChipTarget(group);
      const wanted = (btn.textContent || "").trim().toLowerCase();
      buttons.forEach((other) => {
        const active = other === btn;
        other.classList.toggle("is-active", active);
        other.setAttribute("aria-selected", active ? "true" : "false");
      });
      if (targetList) {
        [...targetList.children].forEach((card) => {
          if (card.classList.contains("ve-search-empty")) return;
          if (wanted === "all" || wanted === "") {
            card.dataset.chipHidden = "0";
            return;
          }
          const badges = [...card.querySelectorAll(".ve-badge")].map((b) =>
            (b.textContent || "").trim().toLowerCase(),
          );
          card.dataset.chipHidden = badges.some((b) => b === wanted) ? "0" : "1";
        });
        syncCardVisibility(targetList);
      }
    });
  });
});

// Live Search Filtering on Rusto `input` widgets
const resolveSearchTarget = (input) => {
  const target = (input.getAttribute("data-live-search") || "").trim();
  if (target && target !== "auto") {
    return (
      document.querySelector(`[data-ve="${CSS.escape(target)}"]`) ||
      document.getElementById(target)
    );
  }
  const docRoot = input.closest(".ve-doc") || document;
  const explicitCollection = docRoot.querySelector("[data-collection]");
  if (explicitCollection) return explicitCollection;
  const chipSibling = docRoot.querySelector("[data-filter-chips]")?.closest(".ve-widget")?.nextElementSibling;
  if (chipSibling?.classList.contains("ve-container")) return chipSibling;
  return [...docRoot.querySelectorAll(".ve-container")].find(
    (c) => c.children.length >= 2 && !c.matches("aside.ve-sidebar"),
  ) || null;
};

document.querySelectorAll("input[data-live-search]").forEach((input) => {
  const apply = () => {
    const list = resolveSearchTarget(input);
    if (!list) return;
    const q = input.value.trim().toLowerCase();
    [...list.children].forEach((card) => {
      if (card.classList.contains("ve-search-empty")) return;
      if (!q) {
        card.dataset.searchHidden = "0";
      } else {
        const hay = (card.textContent || "").toLowerCase();
        card.dataset.searchHidden = hay.includes(q) ? "0" : "1";
      }
    });
    syncCardVisibility(list);
  };
  input.addEventListener("input", apply);
});

const kbdInput = document.querySelector("input[data-kbd]");
if (kbdInput) {
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      kbdInput.focus();
      kbdInput.select();
    }
  });
}

// Native <dialog> Modal & Drawer Triggers (with progressive enhancement fallbacks)
document.querySelectorAll("[data-open-dialog]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const id = btn.getAttribute("data-open-dialog") || "";
    const dlg = document.getElementById(`ve-dlg-${id}`) || document.getElementById(id);
    if (dlg instanceof HTMLDialogElement && !dlg.open) {
      dlg.showModal();
    }
  });
});

document.querySelectorAll("[data-dialog-close]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const dlg = btn.closest("dialog");
    if (dlg instanceof HTMLDialogElement && dlg.open) {
      dlg.close("close");
    }
  });
});

if (!("closedBy" in HTMLDialogElement.prototype)) {
  const isOutside = (e, dlg) => {
    const r = dlg.getBoundingClientRect();
    return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  };
  document.querySelectorAll('dialog.ve-dialog[closedby="any"]').forEach((dlg) => {
    let pressedOutside = false;
    dlg.addEventListener("pointerdown", (e) => {
      pressedOutside = isOutside(e, dlg);
    });
    dlg.addEventListener("pointerup", (e) => {
      if (pressedOutside && isOutside(e, dlg)) dlg.close("backdrop");
    });
  });
}

// Responsive Mobile Sidebar Drawer
document.querySelectorAll("aside[data-sidebar-drawer]").forEach((aside) => {
  const id = aside.id;
  if (!id) return;
  const toggles = [...document.querySelectorAll(`[data-sidebar-toggle="${CSS.escape(id)}"]`)];
  const backdrop = document.querySelector(`[data-sidebar-backdrop="${CSS.escape(id)}"]`);
  const closeBtn = document.querySelector(`[data-sidebar-close="${CSS.escape(id)}"]`);
  let opener = null;

  const setOpen = (open) => {
    aside.classList.toggle("is-open", open);
    if (backdrop) backdrop.hidden = !open;
    toggles.forEach((t) => t.setAttribute("aria-expanded", open ? "true" : "false"));
    if (open) {
      aside.setAttribute("role", "dialog");
      aside.setAttribute("aria-modal", "true");
      closeBtn?.focus({ preventScroll: true });
    } else {
      aside.removeAttribute("role");
      aside.removeAttribute("aria-modal");
      opener?.focus?.();
      opener = null;
    }
  };

  toggles.forEach((btn) => {
    btn.addEventListener("click", () => {
      const next = !aside.classList.contains("is-open");
      if (next) opener = btn;
      setOpen(next);
    });
  });
  backdrop?.addEventListener("click", () => setOpen(false));
  closeBtn?.addEventListener("click", () => setOpen(false));
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && aside.classList.contains("is-open")) {
      setOpen(false);
    }
  });
});

// Rusto Pro Carousel Runtime (Snap + Center Showcase + Autoplay with Reachable Stops)
const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
document.querySelectorAll("[data-carousel]").forEach((carousel) => {
  const mode = carousel.getAttribute("data-carousel") || "snap";
  if (mode === "marquee") return;
  const track = carousel.querySelector(":scope > .ve-carousel-track");
  if (!track) return;
  const slides = [...track.querySelectorAll(":scope > .ve-carousel-slide")];
  if (!slides.length) return;
  const dotsWrap = carousel.querySelector(":scope > .ve-carousel-dots");
  const controlsWrap = carousel.querySelector(":scope > .ve-carousel-controls");
  const statusEl = carousel.querySelector(':scope > [role="status"]');
  const prevBtn = carousel.querySelector(':scope > .ve-carousel-controls [data-direction="previous"]');
  const nextBtn = carousel.querySelector(':scope > .ve-carousel-controls [data-direction="next"]');

  let stops = [0];
  let dots = [];
  let current = 0;
  let lastAnnounced = -1;

  const computeStops = () => {
    const maxScroll = Math.max(0, Math.round(track.scrollWidth - track.clientWidth));
    if (maxScroll <= 4) return [0];
    const raw = slides.map((slide) => {
      const pos =
        mode === "center"
          ? slide.offsetLeft - (track.clientWidth - slide.offsetWidth) / 2
          : slide.offsetLeft - 4;
      return Math.max(0, Math.min(maxScroll, Math.round(pos)));
    });
    const unique = [];
    for (const pos of raw) {
      if (unique.length === 0 || Math.abs(pos - unique[unique.length - 1]) > 8) {
        unique.push(pos);
      }
    }
    if (unique.length > 0 && maxScroll - unique[unique.length - 1] > 16) {
      unique.push(maxScroll);
    }
    return unique.length ? unique : [0];
  };

  const nearestIndex = () => {
    const cur = track.scrollLeft;
    let best = 0;
    let bestDist = Infinity;
    stops.forEach((pos, idx) => {
      const d = Math.abs(pos - cur);
      if (d < bestDist) {
        bestDist = d;
        best = idx;
      }
    });
    return best;
  };

  const syncDots = (idx) => {
    const clamped = Math.max(0, Math.min(stops.length - 1, idx));
    current = clamped;
    dots.forEach((d, i) => {
      if (i === clamped) d.setAttribute("aria-current", "true");
      else d.removeAttribute("aria-current");
    });
  };

  const goTo = (idx, announce = false) => {
    if (stops.length <= 1) return;
    const next = ((idx % stops.length) + stops.length) % stops.length;
    syncDots(next);
    track.scrollTo({
      left: stops[next],
      behavior: prefersReduced ? "instant" : "smooth",
    });
    if (announce && statusEl && next !== lastAnnounced) {
      lastAnnounced = next;
      statusEl.textContent = `Slide ${next + 1} of ${stops.length}`;
    }
  };

  const rebuild = () => {
    const nextStops = computeStops();
    const same =
      nextStops.length === stops.length &&
      nextStops.every((v, i) => Math.abs(v - stops[i]) <= 2);
    stops = nextStops;
    const interactive = stops.length > 1;
    if (controlsWrap) controlsWrap.hidden = !interactive;
    if (dotsWrap) {
      dotsWrap.hidden = !interactive;
      if (!same || dots.length !== stops.length) {
        dotsWrap.innerHTML = "";
        dots = stops.map((_, idx) => {
          const dot = document.createElement("button");
          dot.type = "button";
          dot.className = "ve-carousel-dot";
          dot.setAttribute("aria-label", `Go to slide ${idx + 1} of ${stops.length}`);
          dot.addEventListener("click", () => goTo(idx, true));
          dotsWrap.appendChild(dot);
          return dot;
        });
      }
    }
    syncDots(nearestIndex());
  };

  rebuild();
  if (typeof ResizeObserver !== "undefined") {
    const ro = new ResizeObserver(() => rebuild());
    ro.observe(track);
  } else {
    window.addEventListener("resize", rebuild, { passive: true });
  }

  prevBtn?.addEventListener("click", () => goTo(current - 1, true));
  nextBtn?.addEventListener("click", () => goTo(current + 1, true));

  let raf = 0;
  let settleTimer = 0;
  const onSettled = () => {
    const idx = nearestIndex();
    syncDots(idx);
    if (statusEl && idx !== lastAnnounced) {
      lastAnnounced = idx;
      statusEl.textContent = `Slide ${idx + 1} of ${stops.length}`;
    }
  };
  track.addEventListener(
    "scroll",
    () => {
      if (!raf) {
        raf = requestAnimationFrame(() => {
          raf = 0;
          syncDots(nearestIndex());
        });
      }
      if (!("onscrollend" in window)) {
        clearTimeout(settleTimer);
        settleTimer = setTimeout(onSettled, 140);
      }
    },
    { passive: true },
  );
  if ("onscrollend" in window) {
    track.addEventListener("scrollend", onSettled, { passive: true });
  }

  const autoplayMs = Number(carousel.getAttribute("data-autoplay") || "0");
  if (autoplayMs >= 1500 && !prefersReduced && slides.length > 1) {
    let paused = false;
    carousel.addEventListener("mouseenter", () => { paused = true; });
    carousel.addEventListener("mouseleave", () => { paused = false; });
    carousel.addEventListener("focusin", () => { paused = true; });
    carousel.addEventListener("focusout", () => { paused = false; });
    setInterval(() => {
      if (!paused && !document.hidden && stops.length > 1) goTo(current + 1, false);
    }, autoplayMs);
  }
});

// Rusto Scroll-Reveal & Parallax Runtime
const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
const scrollNodes = [...document.querySelectorAll("[data-ru-scroll]")];
if (scrollNodes.length > 0) {
  if (reduceMotion || typeof IntersectionObserver === "undefined") {
    scrollNodes.forEach((el) => el.classList.add("ru-in-view"));
  } else {
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("ru-in-view");
            io.unobserve(entry.target);
          }
        });
      },
      { threshold: 0.12 },
    );
    scrollNodes.forEach((el) => io.observe(el));
  }
}

const parallaxNodes = [...document.querySelectorAll("[data-ru-parallax]")];
if (parallaxNodes.length > 0 && !reduceMotion) {
  let ticking = false;
  const updateParallax = () => {
    ticking = false;
    const vh = window.innerHeight || 800;
    parallaxNodes.forEach((el) => {
      const speed = Number(el.getAttribute("data-ru-parallax") || "0");
      if (!Number.isFinite(speed) || speed === 0) return;
      const rect = el.getBoundingClientRect();
      const progress = (rect.top + rect.height / 2 - vh / 2) / vh;
      const offset = Math.round(progress * speed * 2);
      el.style.transform = `translate3d(0, ${offset}px, 0)`;
    });
  };
  window.addEventListener(
    "scroll",
    () => {
      if (!ticking) {
        ticking = true;
        requestAnimationFrame(updateParallax);
      }
    },
    { passive: true },
  );
  updateParallax();
}

// Progressive-Enhancement Dynamic Form Submission (/visual/forms)
document.querySelectorAll("form[data-ve-form]").forEach((form) => {
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const status = form.querySelector(".ve-form-status");
    const submitBtn = form.querySelector('button[type="submit"]');
    if (submitBtn) submitBtn.disabled = true;
    if (status) {
      status.hidden = true;
      status.classList.remove("is-error");
    }
    try {
      const body = new URLSearchParams();
      new FormData(form).forEach((val, key) => {
        body.append(key, typeof val === "string" ? val : "");
      });
      const res = await fetch(form.getAttribute("action") || "/visual/forms", {
        method: "POST",
        headers: {
          "Content-Type": "application/x-www-form-urlencoded",
          Accept: "application/json",
        },
        body: body.toString(),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = await res.json().catch(() => ({}));
      const customMsg = form.getAttribute("data-success-msg");
      if (status) {
        status.textContent = customMsg || data.message || "Thank you! Your message has been sent.";
        status.hidden = false;
      }
      form.reset();
    } catch {
      if (status) {
        status.textContent = "Could not send right now. Please try again.";
        status.classList.add("is-error");
        status.hidden = false;
      }
    } finally {
      if (submitBtn) submitBtn.disabled = false;
    }
  });
});

// Live Pledge / Donation Form Runtime (/visual/pledge + optional Stripe Checkout)
document.querySelectorAll("form[data-ve-pledge]").forEach((form) => {
  const amtInput = form.querySelector('input[name="amount"]');
  const submitBtn = form.querySelector("[data-pledge-submit]");
  const status = form.querySelector(".ve-form-status");
  const prefix = form.getAttribute("data-btn-prefix") || "Fund";
  const presets = [...form.querySelectorAll("[data-pledge-preset]")];

  const syncLabel = () => {
    const val = Math.max(1, Math.round(Number(amtInput?.value || 0)));
    if (submitBtn && Number.isFinite(val)) {
      submitBtn.textContent = `${prefix} $${val.toLocaleString()} Now`;
    }
    presets.forEach((btn) => {
      const active = Number(btn.getAttribute("data-pledge-preset")) === val;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", active ? "true" : "false");
    });
  };

  presets.forEach((btn) => {
    btn.addEventListener("click", () => {
      if (amtInput) amtInput.value = btn.getAttribute("data-pledge-preset") || "50";
      syncLabel();
    });
  });
  amtInput?.addEventListener("input", syncLabel);
  syncLabel();

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (submitBtn) submitBtn.disabled = true;
    if (status) {
      status.hidden = true;
      status.classList.remove("is-error");
    }
    try {
      const body = new URLSearchParams();
      new FormData(form).forEach((val, key) => {
        body.append(key, typeof val === "string" ? val : "");
      });
      const res = await fetch(form.getAttribute("action") || "/visual/pledge", {
        method: "POST",
        headers: {
          "Content-Type": "application/x-www-form-urlencoded",
          Accept: "application/json",
        },
        body: body.toString(),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
      if (data.checkout_url) {
        window.location.href = data.checkout_url;
        return;
      }
      if (data.new_raised) {
        document.querySelectorAll(".ve-widget h1, .ve-widget h2, .ve-widget h3, .ve-widget p, [data-pledge-raised]").forEach((el) => {
          const txt = el.textContent || "";
          if (el.hasAttribute("data-pledge-raised") || /^\$\s?[\d,]+/.test(txt.trim())) {
            if (!el.closest("[data-collection]")) {
              el.textContent = data.new_raised;
            }
          } else if (txt.includes("Total Raised $") && !el.closest("[data-collection]")) {
            el.textContent = `Total Raised ${data.new_raised}`;
          }
        });
      }
      if (typeof data.new_pct === "number") {
        document.querySelectorAll(".ve-progress-fill").forEach((bar) => {
          if (!bar.closest("[data-collection]")) {
            bar.className = `ve-progress-fill ve-pct-${Math.min(100, Math.max(0, data.new_pct))}`;
          }
        });
      }
      const customMsg = form.getAttribute("data-success-msg");
      if (status) {
        status.textContent = customMsg || data.message || "Thank you for backing this project!";
        status.hidden = false;
      }
      form.reset();
      syncLabel();
    } catch (err) {
      if (status) {
        status.textContent = err?.message || "Could not process pledge right now. Please try again.";
        status.classList.add("is-error");
        status.hidden = false;
      }
    } finally {
      if (submitBtn) submitBtn.disabled = false;
    }
  });
});

// Dynamic Active Navigation Highlighting in Global Header
(() => {
  const header = document.querySelector(".ve-global-header");
  if (!header) return;
  const norm = (p) => {
    const clean = (p || "/").split(/[?#]/)[0].replace(/\/+$/, "");
    return clean === "" ? "/" : clean.toLowerCase();
  };
  const currentPath = norm(window.location.pathname);
  const links = [...header.querySelectorAll("a.ve-button[href], nav a[href]")].filter((a) => {
    const href = (a.getAttribute("href") || "").trim();
    return href.startsWith("/") && !href.startsWith("//");
  });
  if (!links.length) return;

  const isSectionMatch = (path, href) => {
    if (href === "/") return path === "/";
    if (path === href || path.startsWith(`${href}/`) || path.startsWith(`${href}-`)) return true;
    const singular = href.endsWith("ies")
      ? `${href.slice(0, -3)}y`
      : href.endsWith("s")
        ? href.slice(0, -1)
        : "";
    return Boolean(singular && (path === singular || path.startsWith(`${singular}/`)));
  };

  let matched = links.find((a) => norm(a.getAttribute("href")) === currentPath);
  if (!matched) {
    matched = links.find((a) => isSectionMatch(currentPath, norm(a.getAttribute("href"))));
  }
  if (!matched && currentPath !== "/") {
    matched = links.find((a) => ["/news", "/blog", "/articles", "/posts"].includes(norm(a.getAttribute("href"))));
  }

  links.forEach((a) => {
    if (a === matched) {
      a.setAttribute("aria-current", "page");
      a.classList.add("is-current-nav");
    } else {
      a.removeAttribute("aria-current");
      a.classList.remove("is-current-nav");
    }
  });
})();
