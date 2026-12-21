// Steamed Potato motion: the small bits of script the animations in motion.css
// need. app.js calls Motion.* at the right moments; all looks live in CSS.
"use strict";

const Motion = (() => {
  const q = (s) => document.querySelector(s);
  const body = document.body;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let splashPending = true;
  let enterTimer = null;

  // Remove a one-shot class once its animation is over, so the next time
  // the same thing happens it plays again.
  function oneShot(n, cls, ms) {
    if (!n) return;
    n.classList.remove(cls);
    void n.offsetWidth; // restart the animation
    n.classList.add(cls);
    clearTimeout(n._motionTimer);
    n._motionTimer = setTimeout(() => n.classList.remove(cls), ms);
  }

  // ---------- Tabs ----------
  function placeUnderline(snap) {
    const u = q(".uline"), cur = q(".place.current");
    if (!u || !cur) return;
    u.classList.toggle("snap", !!snap);
    u.style.transform = `translateX(${cur.offsetLeft + cur.offsetWidth / 2 - 14}px)`;
    if (snap) { void u.offsetWidth; u.classList.remove("snap"); }
  }
  // dir: +1 when moving right (RB), -1 left (LB).
  function tab(screen, dir) {
    placeUnderline(false);
    const from = dir < 0 ? "left" : "right";
    for (const n of [screen, q("#dock-row")]) {
      if (!n || n.style.display === "none") continue;
      n.dataset.from = from;
      oneShot(n, "enter", 400);
    }
  }

  // ---------- Menu show ----------
  // Called when the menu hides: hold it invisible until it is in front again,
  // so it never flashes up fully drawn and then animates.
  function menuOut() {
    clearTimeout(enterTimer);
    body.classList.remove("entering");
    body.classList.add("pre-enter");
  }
  function menuIn() {
    if (!body.classList.contains("pre-enter") && !splashPending) return;
    body.classList.remove("pre-enter");
    body.classList.remove("entering");
    void body.offsetWidth;
    body.classList.add("entering");
    clearTimeout(enterTimer);
    enterTimer = setTimeout(() => body.classList.remove("entering"), 900);
    if (splashPending) {
      splashPending = false;
      const sp = q("#splash");
      if (sp && body.dataset.animLogoStart !== "none" && !reduced.matches) {
        sp.classList.add("play");
        setTimeout(() => sp.remove(), 4000);
      } else if (sp) sp.remove();
    }
    requestAnimationFrame(() => placeUnderline(true));
  }

  // ---------- Focus ----------
  // Glide mode: size and move one ring to the focused widget, matching the
  // outline that widget would have drawn itself.
  function ringTarget(n) {
    if (n.classList.contains("tile")) return n.querySelector(".tile-face") || n;
    if (n.classList.contains("pick")) return n.querySelector(".pick-face") || n;
    if (n.classList.contains("sp-tile")) return n.querySelector(".face") || n;
    if (n.classList.contains("dock-btn")) return n.querySelector(".circle") || n;
    return n;
  }
  let current = null;
  function focus(n, snap) {
    current = n || null;
    const ring = q("#focus-ring");
    if (!ring) return;
    if (body.dataset.animFocus !== "glide" || !n) { ring.classList.remove("on"); return; }
    const stage = q("#stage");
    const t = ringTarget(n);
    const s = stage.getBoundingClientRect().width / 1920 || 1;
    const sr = stage.getBoundingClientRect(), r = t.getBoundingClientRect();
    const cs = getComputedStyle(t);
    const w = parseFloat(cs.outlineWidth) || 6, off = parseFloat(cs.outlineOffset) || 0;
    const pad = w + off;
    const x = (r.left - sr.left) / s - pad, y = (r.top - sr.top) / s - pad;
    const radius = parseFloat(cs.borderTopLeftRadius) || 0;
    const wasOn = ring.classList.contains("on");
    ring.classList.toggle("snap", !!snap || !wasOn || reduced.matches);
    ring.style.borderWidth = `${w}px`;
    ring.style.width = `${r.width / s + pad * 2}px`;
    ring.style.height = `${r.height / s + pad * 2}px`;
    ring.style.borderRadius = cs.borderTopLeftRadius.endsWith("%") ? "50%" : `${radius ? radius + pad : 0}px`;
    ring.style.transform = `translate(${x}px, ${y}px)`;
    ring.classList.add("on");
    if (ring.classList.contains("snap")) { void ring.offsetWidth; ring.classList.remove("snap"); }
  }

  // A widget measured while its page or pop-up was still sliding in sits
  // slightly off: once that animation ends, move the ring to where it settled.
  document.addEventListener("animationend", (e) => {
    if (current && e.target instanceof Element && e.target.contains(current)) focus(current, false);
  });

  return { tab, menuIn, menuOut, focus, placeUnderline };
})();
