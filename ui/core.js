// Steamed Potato menu. The controller is read in Rust; this page gets "pad"
// events (button names) and moves an amber focus ring between widgets.
"use strict";

const T = window.__TAURI__;
// Commands that fail say so on screen instead of silently doing nothing.
const QUIET = new Set(["list_displays", "discord_hide", "set_pointer", "get_volume", "list_outputs", "get_state", "pin_tiles", "service_tiles", "ambient_art", "update_status", "update_later", "network_status", "steam_running"]);
const invoke = (cmd, args) => T.core.invoke(cmd, args).catch((e) => {
  console.error(cmd, e);
  if (!QUIET.has(cmd)) note("That didn't work" + (e ? `: ${String(e).slice(0, 80)}` : ""));
  return null;
});
// Listen only to events sent to this window: a plain global listen also hears
// the keyboard's events, so one press would act in both places.
const ME = T.webviewWindow.getCurrentWebviewWindow();
const listen = (ev, fn) => ME.listen(ev, (e) => fn(e.payload));

// ---------- Tiny DOM helpers (text always goes in as text, never as HTML) ----------
function el(tag, props = {}, ...kids) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null) continue;
    if (k === "class") n.className = v;
    else if (k === "style") n.setAttribute("style", v);
    else if (k.startsWith("data-")) n.setAttribute(k, v);
    else n[k] = v;
  }
  for (const k of kids.flat()) if (k != null) n.append(k instanceof Node ? k : document.createTextNode(String(k)));
  return n;
}
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

// Our own icons (static strings written here, never data from outside).
const ICONS = {
  mouse: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linejoin="round"><path d="M5 3l14 8-6 1.5L10 19z"/></svg>',
  keyboard: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/></svg>',
  volume: '<svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linejoin="round"><path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16.5 8.5a5 5 0 0 1 0 7" stroke-linecap="round"/></svg>',
  muted: '<svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linejoin="round"><path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16 9l5 6M21 9l-5 6" stroke-linecap="round"/></svg>',
  headphones: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="4" height="6" rx="1.5"/><rect x="17" y="14" width="4" height="6" rx="1.5"/></svg>',
  bluetooth: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 7l10 10-5 5V2l5 5L7 17"/></svg>',
  display: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="4" width="19" height="12.5" rx="2"/><path d="M8.5 20.5h7M12 16.5v4"/></svg>',
  phone: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="6.5" y="2.5" width="11" height="19" rx="2.5"/><path d="M10.5 18.5h3"/></svg>',
  power: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round"><path d="M12 3v9"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/></svg>',
  bolt: '<svg width="14" height="20" viewBox="0 0 18 22" fill="#6FD08C"><path d="M10 1 2 13h6l-1 8 9-12h-6l1-8z"/></svg>',
  badge: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="2" stroke-linejoin="round"><path d="M6 4l13 7.4-5.6 1.4L10.6 18.5z"/></svg>',
  plus: '<svg width="72" height="72" viewBox="0 0 24 24" fill="none" stroke="#B8C1CC" stroke-width="1.6" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  plug: '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#B8C1CC" stroke-width="2" stroke-linecap="round"><path d="M9 2v6M15 2v6M6 8h12v4a6 6 0 0 1-12 0zM12 18v4"/></svg>',
};
function icon(name) { const s = el("span"); s.innerHTML = ICONS[name] || ""; return s.firstElementChild; }
$$("[data-icon]").forEach((n) => n.replaceChildren(icon(n.dataset.icon)));

// ---------- Theme (themes.css) ----------
const THEMES = ["glass", "classic", "blocks"];
function applyTheme(name) {
  document.body.dataset.theme = THEMES.includes(name) ? name : "glass";
  // Sizes change with the fonts, so move the focus ring once they have loaded.
  document.fonts.ready.then(() => { if (ui.focus) Motion.focus(ui.focus, true); });
}

// ---------- Scale the 1920 x 1080 design to the screen ----------
function fit() {
  const s = Math.min(innerWidth / 1920, innerHeight / 1080);
  const stage = $("#stage");
  stage.style.transform = `translate(${(innerWidth - 1920 * s) / 2}px, ${(innerHeight - 1080 * s) / 2}px) scale(${s})`;
  if (ui.tab === "discord") placeDiscord();
  Motion.placeUnderline(true);
  if (ui.focus) Motion.focus(ui.focus, true);
}
addEventListener("resize", fit);

// ---------- State ----------
const ui = {
  tab: "home",
  layer: null,        // id of an open popover or full-screen layer
  focus: null,        // the focused element
  lastFocus: {},      // last focused element per tab, to come back to
  mode: "menu",
  controllers: [],
  nowPlaying: null,
  windows: [],
  volume: null,
  outputs: [],
  ambientMinutes: 10,
  idleSince: Date.now(),
  holdFired: false,
};
const TABS = ["home", "windows", "discord", "watch"];

// ---------- Focus engine: spatial navigation between .f elements ----------
function scope() {
  if (ui.layer) return $("#" + ui.layer);
  const screen = $("#" + ui.tab);
  const dock = ["home", "watch"].includes(ui.tab) ? $("#dock-row") : null;
  return [screen, dock].filter(Boolean);
}
function focusables() {
  const roots = [].concat(scope());
  return roots.flatMap((r) => $$(".f", r)).filter((n) => n.offsetParent !== null);
}
function setFocus(n) {
  // Clear every mark, not just the last one: a sheet opening forgets the focus
  // without clearing it.
  $$(".focused").forEach((x) => x.classList.remove("focused"));
  ui.focus = n || null;
  if (n) {
    n.classList.add("focused");
    n.scrollIntoView({ block: "nearest" });
    if (!ui.layer) ui.lastFocus[ui.tab] = n;
    n.dispatchEvent(new CustomEvent("focusin-pad"));
  }
  // "X Unpin" shows in the legend only while a pinned tile has the focus.
  const legendX = $("#legend-x");
  if (legendX) legendX.hidden = !(n && n.dataset.act === "pin");
  const legendY = $("#legend-y");
  if (legendY) legendY.hidden = !(n && n.dataset.act === "pin");
  Motion.focus(n, ui.snapRing);
  ui.snapRing = false;
}
function ensureFocus() {
  const list = focusables();
  if (ui.focus && list.includes(ui.focus)) return;
  const remembered = !ui.layer && ui.lastFocus[ui.tab];
  setFocus(remembered && list.includes(remembered) ? remembered : list[0]);
}
function move(dir) {
  const list = focusables();
  if (!ui.focus || !list.includes(ui.focus)) return ensureFocus();
  const a = ui.focus.getBoundingClientRect();
  const ax = a.left + a.width / 2, ay = a.top + a.height / 2;
  let best = null, bestScore = Infinity;
  for (const n of list) {
    if (n === ui.focus) continue;
    const b = n.getBoundingClientRect();
    const bx = b.left + b.width / 2, by = b.top + b.height / 2;
    const dx = bx - ax, dy = by - ay;
    let main, side;
    if (dir === "left") { if (b.right > a.left + 1 && dx >= -1) continue; main = -dx; side = Math.abs(dy); }
    if (dir === "right") { if (b.left < a.right - 1 && dx <= 1) continue; main = dx; side = Math.abs(dy); }
    if (dir === "up") { if (b.bottom > a.top + 1 && dy >= -1) continue; main = -dy; side = Math.abs(dx); }
    if (dir === "down") { if (b.top < a.bottom - 1 && dy <= 1) continue; main = dy; side = Math.abs(dx); }
    if (main <= 0) continue;
    const score = main + side * 2.2;
    if (score < bestScore) { bestScore = score; best = n; }
  }
  if (best) setFocus(best);
}

// ---------- Tabs ----------
function showTab(tab, dir) {
  if (!TABS.includes(tab)) return;
  const changed = tab !== ui.tab;
  if (dir == null) dir = TABS.indexOf(tab) - TABS.indexOf(ui.tab);
  closeLayer();
  ui.tab = tab;
  $$(".place").forEach((p) => p.classList.toggle("current", p.dataset.tab === tab));
  $$(".screen").forEach((s) => s.classList.toggle("active", s.id === tab));
  $("#dock-row").style.display = ["home", "watch"].includes(tab) ? "" : "none";
  if (tab === "windows") refreshWindows();
  if (tab === "discord") placeDiscord(); else { invoke("discord_hide"); setPointer(false); }
  if (tab === "watch") loadServices();
  if (changed) Motion.tab($("#" + tab), dir);
  if (typeof syncMediaTimer === "function") syncMediaTimer();
  ui.focus = null;
  ui.snapRing = true;
  ensureFocus();
}
function cycleTab(step) {
  showTab(TABS[(TABS.indexOf(ui.tab) + step + TABS.length) % TABS.length], step);
}

// ---------- Layers (popovers and full-screen sheets) ----------
function openLayer(id, anchor) {
  closeLayer();
  const n = $("#" + id);
  n.classList.add("open");
  if (anchor && n.classList.contains("popover")) {
    // Rise out of the dock circle that opened it.
    const stage = $("#stage").getBoundingClientRect(), s = stage.width / 1920;
    const r = anchor.getBoundingClientRect();
    const center = (r.left + r.width / 2 - stage.left) / s;
    n.style.left = Math.max(40, Math.min(1880 - n.offsetWidth, center - n.offsetWidth / 2)) + "px";
  }
  ui.layer = id;
  if (ui.tab === "discord" || id === "pair" || id === "ambient" || id === "phone-pair") invoke("discord_hide");
  ui.focus = null;
  ensureFocus();
}
const layerCleanups = {};
function onLayerClose(id, fn) { layerCleanups[id] = fn; }
function closeLayer() {
  if (!ui.layer) return;
  const id = ui.layer;
  $("#" + id).classList.remove("open");
  document.body.classList.remove("opt-open");
  ui.layer = null;
  if (id === "pair") invoke("bt_scan", { on: false });
  if (id === "phone-pair") invoke("phone_pairing", { open: false });
  if (layerCleanups[id]) layerCleanups[id]();
  ui.focus = null;
  ensureFocus();
  if (ui.tab === "discord") placeDiscord();
}

// ---------- Small note at the bottom ----------
let noteTimer = null;
function note(text) {
  const n = $("#note");
  n.textContent = text; n.classList.add("show");
  clearTimeout(noteTimer); noteTimer = setTimeout(() => n.classList.remove("show"), 3500);
}
