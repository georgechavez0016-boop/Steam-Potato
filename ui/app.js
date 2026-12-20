// Steam Potato menu. The controller is read in Rust; this page gets "pad"
// events (button names) and moves an amber focus ring between widgets.
"use strict";

const T = window.__TAURI__;
// Commands that fail say so on screen instead of silently doing nothing.
const QUIET = new Set(["list_displays", "discord_hide", "set_pointer", "get_volume", "list_outputs", "get_state", "pin_tiles", "service_tiles", "ambient_art"]);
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
  power: '<svg width="38" height="38" viewBox="0 0 24 24" fill="none" stroke="#E9EDF2" stroke-width="1.8" stroke-linecap="round"><path d="M12 3v9"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/></svg>',
  bolt: '<svg width="14" height="20" viewBox="0 0 18 22" fill="#6FD08C"><path d="M10 1 2 13h6l-1 8 9-12h-6l1-8z"/></svg>',
  plug: '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="#B8C1CC" stroke-width="2" stroke-linecap="round"><path d="M9 2v6M15 2v6M6 8h12v4a6 6 0 0 1-12 0zM12 18v4"/></svg>',
};
function icon(name) { const s = el("span"); s.innerHTML = ICONS[name] || ""; return s.firstElementChild; }
$$("[data-icon]").forEach((n) => n.replaceChildren(icon(n.dataset.icon)));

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
  if (ui.focus) ui.focus.classList.remove("focused");
  ui.focus = n || null;
  if (n) {
    n.classList.add("focused");
    n.scrollIntoView({ block: "nearest" });
    if (!ui.layer) ui.lastFocus[ui.tab] = n;
    n.dispatchEvent(new CustomEvent("focusin-pad"));
  }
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
  if (ui.tab === "discord" || id === "pair" || id === "ambient") invoke("discord_hide");
  ui.focus = null;
  ensureFocus();
}
function closeLayer() {
  if (!ui.layer) return;
  const id = ui.layer;
  $("#" + id).classList.remove("open");
  ui.layer = null;
  if (id === "pair") invoke("bt_scan", { on: false });
  ui.focus = null;
  ensureFocus();
  if (ui.tab === "discord") placeDiscord();
}

// ---------- Status capsules: one per controller, battery as a ring ----------
function batteryRing(p) {
  const C = 125.7;
  const low = p.battery >= 0 && p.battery < 20 && !p.charging;
  const pct = Math.max(0, p.battery);
  const color = low ? "#F2B544" : "#6FD08C";
  const show = !p.wired && p.battery >= 0;
  const svg = `<svg width="48" height="48" viewBox="0 0 48 48"><circle cx="24" cy="24" r="20" fill="none" stroke="#2A3240" stroke-width="4"/>` +
    (show ? `<circle cx="24" cy="24" r="20" fill="none" stroke="${color}" stroke-width="4" stroke-linecap="round" stroke-dasharray="${(C * pct / 100).toFixed(1)} ${C}" transform="rotate(-90 24 24)"/>` : "") +
    `<text x="24" y="30" text-anchor="middle" font-size="17" font-weight="700" fill="#E9EDF2" font-family="Inter">${Number(p.player) | 0}</text></svg>`;
  const s = el("span"); s.innerHTML = svg; return s.firstElementChild;
}
function capsule(p) {
  const low = p.battery >= 0 && p.battery < 20 && !p.charging && !p.wired;
  const pct = el("span", { class: "pct" });
  if (p.wired || p.battery < 0) pct.append(icon("plug"), "Wired");
  else { if (p.charging) pct.append(icon("bolt")); pct.append(`${p.battery}%`); }
  const c = el("span", { class: "capsule" + (low ? " low" : "") }, batteryRing(p), pct);
  c.setAttribute("aria-label", `${p.name}, player ${p.player}, ${p.wired ? "wired" : p.battery + " percent"}`);
  return c;
}
function renderControllers() {
  const box = $("#status");
  if (!ui.controllers.length) {
    box.replaceChildren(el("span", { class: "capsule empty" }, "No controller · plug one in or press Pair"));
  } else {
    box.replaceChildren(...ui.controllers.map(capsule));
  }
  $("#amb-pads").replaceChildren(...ui.controllers.map(capsule));
  const conn = $("#bt-connected");
  conn.replaceChildren(...(ui.controllers.length ? ui.controllers.map((p) =>
    el("div", { class: "dev-row" }, el("div", {}, p.name, el("small", {}, `Player ${p.player} · ${p.wired ? "wired" : p.battery >= 0 ? p.battery + "%" : "connected"}`)))) :
    [el("div", { class: "empty-note" }, "None yet.")]));
}

// ---------- Home ----------
function fmtSince(secs) {
  if (!secs) return "Running";
  const m = Math.floor(secs / 60), h = Math.floor(m / 60);
  if (h) return `Running for ${h} h ${m % 60} min`;
  return m ? `Running for ${m} min` : "Just started";
}
function holdRing() {
  const s = el("span");
  s.innerHTML = '<svg class="hold-ring" width="26" height="26" viewBox="0 0 26 26"><circle class="track" cx="13" cy="13" r="10" fill="none" stroke-width="3"/><circle class="fill" cx="13" cy="13" r="10" fill="none" stroke-width="3" stroke-dasharray="0 62.8" stroke-linecap="round" transform="rotate(-90 13 13)"/></svg>';
  return s.firstElementChild;
}
function renderLive() {
  const box = $("#live");
  const np = ui.nowPlaying;
  if (!np) {
    box.className = "live idle";
    box.replaceChildren("Nothing running yet. Pick something below.");
    return;
  }
  box.className = "live";
  const art = el("div", { class: "live-art", style: `background:${np.tint || "#263042"}` });
  if (np.icon) art.append(el("img", { src: np.icon, alt: "" }));
  const force = el("button", { class: "pill danger f", "data-act": "np-force", "data-hold-y": "2000" }, holdRing(), "Hold Y: force close");
  box.replaceChildren(art, el("div", { class: "live-body" },
    el("span", { class: "live-tag" }, "Now playing"),
    el("span", { class: "live-title" }, np.title),
    el("span", { class: "live-sub" }, fmtSince(np.since_secs)),
    el("div", { class: "live-actions" },
      el("button", { class: "pill primary f", "data-act": "np-resume" }, "Resume"),
      el("button", { class: "pill f", "data-act": "np-close" }, "Close"),
      force)));
  ui.focus = null;
  ensureFocus();
}
function tile(t, i, kind) {
  const face = el("span", { class: "tile-face", style: `background:${t.tint || "#1F2733"}` });
  if (t.icon) face.append(el("img", { src: t.icon, alt: "" }));
  else face.append(el("span", { class: "letter" }, (t.name || "?").slice(0, 1).toUpperCase()));
  return el("button", { class: "tile f", "data-act": kind, "data-index": String(i) }, face, el("span", { class: "tile-name" }, t.name));
}
async function loadPins() {
  const pins = (await invoke("pin_tiles")) || [];
  const box = $("#pins");
  const keep = ui.focus && box.contains(ui.focus) ? ui.focus.dataset.index : null;
  box.replaceChildren(...pins.map((t, i) => tile(t, i, "pin")));
  if (keep != null) { ui.focus = null; const n = $(`[data-index="${keep}"]`, box); if (n) setFocus(n); }
  ensureFocus();
}
function tick() {
  const now = new Date();
  const time = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }).replace(/\s?[AP]M$/i, "");
  const date = now.toLocaleDateString([], { weekday: "long", month: "long", day: "numeric" });
  $("#time").textContent = time; $("#date").textContent = date;
  $("#amb-time").textContent = time; $("#amb-date").textContent = date;
  renderScene(now);
  // After 20 s without input, stop the decorative loops (twinkling stars,
  // logo steam): on a big screen they keep the GPU redrawing all the time.
  document.body.classList.toggle("calm", Date.now() - ui.idleSince > 20000);
  // Ambient mode after a quiet spell on Home.
  if (ui.ambientMinutes > 0 && ui.mode === "menu" && ui.tab === "home" && !ui.layer &&
      Date.now() - ui.idleSince > ui.ambientMinutes * 60000) startAmbient();
}

// ---------- Couch hills backdrop ----------
// Rolling hills under a sky that follows the clock. Redrawn only when the
// part of the day changes, so it costs nothing between those moments.
const SKIES = {
  morning: { top: "#0D1117", mid: "#11202A", band: "rgba(111,208,180,.16)", sun: "#FFE08A", sunA: .14, hills: ["#13202A", "#101A22", "#0D1117"], stars: 0 },
  day:     { top: "#0D1117", mid: "#121C2A", band: "rgba(120,170,230,.12)", sun: "#E9EDF2", sunA: .08, hills: ["#141E2B", "#111923", "#0D1117"], stars: 0 },
  evening: { top: "#0D1117", mid: "#1A1A26", band: "rgba(242,181,68,.22)", sun: "#F2B544", sunA: .18, hills: ["#131A26", "#10161F", "#0D1117"], stars: .25 },
  night:   { top: "#080B12", mid: "#0D1320", band: "rgba(90,120,200,.14)", sun: "#C9D6F2", sunA: .10, hills: ["#111827", "#0E1420", "#0B1018"], stars: 1 },
};
function partOfDay(h) { return h >= 5 && h < 11 ? "morning" : h >= 11 && h < 17 ? "day" : h >= 17 && h < 21 ? "evening" : "night"; }
let scenePart = null;
function renderScene(now = new Date()) {
  const part = partOfDay(now.getHours());
  if (part === scenePart) return;
  scenePart = part;
  const t = SKIES[part];
  let stars = "";
  if (t.stars) for (let i = 0; i < 40; i++) {
    stars += `<circle cx="${(i * 977) % 1920}" cy="${30 + (i * 613) % 520}" r="${1 + (i % 3) * .6}" fill="#E9EDF2"/>`;
  }
  $("#scene").innerHTML = `<svg viewBox="0 0 1920 1080" preserveAspectRatio="xMidYMax slice">
    <defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${t.top}"/><stop offset=".55" stop-color="${t.mid}"/><stop offset=".72" stop-color="${t.band}"/><stop offset=".78" stop-color="${t.mid}"/></linearGradient>
    <radialGradient id="sun" cx="1480" cy="760" r="420" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="${t.sun}" stop-opacity="${t.sunA}"/><stop offset="1" stop-color="${t.sun}" stop-opacity="0"/></radialGradient></defs>
    <rect width="1920" height="1080" fill="${t.top}"/><rect width="1920" height="1080" fill="url(#sky)"/>
    <g class="stars" opacity="${t.stars}">${stars}</g>
    <circle cx="1480" cy="760" r="420" fill="url(#sun)"/>
    <path d="M0 800C260 700 520 690 760 760S1240 860 1500 770 1800 690 1920 720V1080H0z" fill="${t.hills[0]}"/>
    <path d="M0 880C300 820 560 860 860 900S1400 860 1640 850 1860 880 1920 890V1080H0z" fill="${t.hills[1]}"/>
    <path d="M0 960C380 930 760 990 1100 980S1700 940 1920 960V1080H0z" fill="${t.hills[2]}"/>
  </svg>`;
}

// ---------- Windows tab ----------
async function refreshWindows() {
  ui.windows = (await invoke("list_windows")) || [];
  const list = $("#win-list");
  const keep = ui.focus && list.contains(ui.focus) ? ui.focus.dataset.hwnd : null;
  const rows = ui.windows.map((w) => {
    const ic = el("span", { class: "icon", style: `background:${w.tint || "#1F2733"}` });
    if (w.icon) ic.append(el("img", { src: w.icon, alt: "" }));
    const exe = (w.exe || "").split(/[\\/]/).pop().replace(/\.exe$/i, "");
    const row = el("button", { class: "win-row f", "data-act": "win", "data-hwnd": String(w.hwnd), "data-pid": String(w.pid), "data-exe": w.exe || "", "data-hold-y": "2000" },
      ic, el("div", {}, el("div", { class: "t" }, w.title), el("div", { class: "s" }, exe)));
    row.addEventListener("focusin-pad", () => { $("#win-name").textContent = w.title; });
    return row;
  });
  list.replaceChildren(el("h2", {}, "Open windows"), ...(rows.length ? rows : [el("div", { class: "empty-note" }, "No open windows.")]));
  ui.focus = null;
  const again = keep && $(`[data-hwnd="${keep}"]`, list);
  if (again && ui.tab === "windows") setFocus(again); else if (ui.tab === "windows") ensureFocus();
}

// ---------- Discord tab ----------
function placeDiscord() {
  if (ui.tab !== "discord" || ui.layer) return;
  requestAnimationFrame(() => {
    const r = $("#dc-slot").getBoundingClientRect();
    invoke("discord_show", { x: r.left, y: r.top, w: r.width, h: r.height });
  });
}
function setPointer(on) {
  document.body.classList.toggle("pointer", on);
  invoke("set_pointer", { on });
}

// ---------- Watch tab ----------
async function loadServices() {
  const tiles = (await invoke("service_tiles")) || [];
  $("#services").replaceChildren(...tiles.map((t, i) => tile(t, i, "service")));
  if (ui.tab === "watch") ensureFocus();
}

// ---------- Volume and sound output ----------
function renderVolume() {
  const v = ui.volume;
  if (!v) return;
  $("#vol-ring").setAttribute("stroke-dasharray", `${(276.5 * (v.muted ? 0 : v.level) / 100).toFixed(1)} 276.5`);
  $("#vol-label").textContent = v.muted ? "Muted" : `Volume ${v.level}`;
  $("#vol-num").textContent = v.muted ? "Muted" : String(v.level);
  $("#vol-fill").style.width = (v.muted ? 0 : v.level) + "%";
  $("#mute-item").firstChild.textContent = v.muted ? "Unmute" : "Mute";
  const vi = $("#dock-volume [data-icon]") || $("#dock-volume .circle > span:last-child");
  if (vi) vi.replaceChildren(icon(v.muted ? "muted" : "volume"));
}
async function refreshVolume() { ui.volume = await invoke("get_volume"); renderVolume(); }
async function refreshOutputs() {
  ui.outputs = (await invoke("list_outputs")) || [];
  const cur = ui.outputs.find((o) => o.default);
  // Windows' full names: "Speakers (Steam Streaming Speakers)" tells two
  // "Speakers" apart, so the name is never shortened.
  $("#out-label").textContent = cur ? cur.name : "Sound output";
  $("#out-list").replaceChildren(...ui.outputs.map((o) =>
    el("button", { class: "menu-item f", "data-act": "set-output", "data-id": o.id },
      o.name, o.default ? el("span", { class: "check" }, "Playing now") : null)));
}

// ---------- Display: main screen, Win+P modes, HDR ----------
async function refreshDisplays() {
  const lay = (await invoke("list_displays")) || { screens: [], mode: "single" };
  ui.displays = lay;
  const main = lay.screens.find((d) => d.primary) || lay.screens.find((d) => d.active);
  $("#disp-label").textContent = main ? main.name : "Display";
  const detail = (d) => d.active ? [`${d.width} × ${d.height}`, d.hz ? `${d.hz} Hz` : "", d.connection].filter(Boolean).join(" · ") : ["Off now", d.connection].filter(Boolean).join(" · ");
  $("#disp-main").replaceChildren(...lay.screens.map((d) =>
    el("button", { class: "menu-item f", "data-act": "disp-main", "data-id": d.id, "data-name": d.name },
      d.name, d.primary && lay.mode !== "duplicate" ? el("span", { class: "check" }, "Main now") : null, el("small", {}, detail(d)))));
  $("#disp-hdr").replaceChildren(...(main && main.hdr_supported ? [
    el("button", { class: "menu-item f", "data-act": "disp-hdr", "data-id": main.id, "data-on": main.hdr_on ? "1" : "0" },
      `HDR on ${main.name}`, el("span", { class: "check", style: main.hdr_on ? "" : "color:var(--text-2)" }, main.hdr_on ? "On" : "Off"))] : []));
  const modes = [];
  if (lay.screens.length > 1) {
    modes.push(el("button", { class: "menu-item f", "data-act": "disp-mode", "data-mode": "extend" }, "Extend",
      lay.mode === "extend" ? el("span", { class: "check" }, "Now") : null, el("small", {}, "Both on; menu and games on the main one")));
    for (const d of lay.screens) modes.push(el("button", { class: "menu-item f", "data-act": "disp-only", "data-id": d.id, "data-name": d.name },
      `${d.name} only`, lay.mode === "single" && d.active ? el("span", { class: "check" }, "Now") : null));
    modes.push(el("button", { class: "menu-item f", "data-act": "disp-mode", "data-mode": "duplicate" }, "Duplicate",
      lay.mode === "duplicate" ? el("span", { class: "check" }, "Now") : null));
  }
  $("#disp-modes").replaceChildren(...modes);
}
let dispTimer = null;
function dispCountdown(on) {
  clearInterval(dispTimer); dispTimer = null;
  if (!on) return;
  const end = Date.now() + 15000;
  const tick = () => {
    const left = Math.max(0, end - Date.now());
    $("#disp-secs").textContent = `${Math.ceil(left / 1000)} s`;
    $("#disp-fill").style.width = `${(left / 150).toFixed(1)}%`;
  };
  tick(); dispTimer = setInterval(tick, 200);
}
async function changeDisplay(kind, id, name) {
  note("Changing the display…");
  const ok = await invoke("display_change", { kind, id });
  if (!ok) { note("Windows didn't accept that layout"); await refreshDisplays(); return; }
  const q = kind === "primary" ? `Keep ${name} as the main display?`
    : kind === "only" ? `Keep using only ${name}?`
    : kind === "extend" ? "Keep both screens extended?" : "Keep both screens showing the same picture?";
  $("#note").classList.remove("show");
  $("#disp-q").textContent = q;
  openLayer("disp-confirm");
  dispCountdown(true);
}
async function revertDisplay() {
  dispCountdown(false);
  await invoke("revert_display");
  if (ui.layer === "disp-confirm") closeLayer();
  await refreshDisplays();
  note("Went back to the previous layout");
}

// ---------- Pairing ----------
let btFound = [];
function renderBt() {
  const box = $("#bt-found");
  box.replaceChildren(...(btFound.length ? btFound.map((d) =>
    el("button", { class: "dev-row f", "data-act": "bt-pair", "data-id": d.id },
      el("div", {}, d.name, el("small", {}, d.controller ? "Controller · ready to pair" : "Ready to pair")),
      el("span", { class: "state" }, "A Pair"))) :
    [el("div", { class: "empty-note" }, "Nothing in pairing mode yet. Follow the steps on the right.")]));
  if (ui.layer === "pair") ensureFocus();
}

// ---------- Ambient mode ----------
let ambientArt = [], ambientIdx = 0, ambientTimer = null;
async function startAmbient() {
  if (ui.layer === "ambient") return;
  openLayer("ambient");
  if (!ambientArt.length) ambientArt = (await invoke("ambient_art")) || [];
  showArt();
  clearInterval(ambientTimer);
  ambientTimer = setInterval(showArt, 20000);
}
function showArt() {
  if (!ambientArt.length) return;
  const a = $("#art-a"), b = $("#art-b");
  const [on, off] = a.classList.contains("show") ? [b, a] : [a, b];
  on.style.backgroundImage = `url("${ambientArt[ambientIdx++ % ambientArt.length]}")`;
  on.classList.add("show"); off.classList.remove("show");
}
function stopAmbient() { clearInterval(ambientTimer); closeLayer(); }

// ---------- Small note at the bottom ----------
let noteTimer = null;
function note(text) {
  const n = $("#note");
  n.textContent = text; n.classList.add("show");
  clearTimeout(noteTimer); noteTimer = setTimeout(() => n.classList.remove("show"), 3500);
}

// ---------- Actions ----------
async function activate(n) {
  if (!n) return;
  if (n.dataset.holdA) { note("Hold A to confirm"); return; }
  const act = n.dataset.act, i = Number(n.dataset.index);
  switch (act) {
    case "pin": invoke("launch_pin", { index: i }); break;
    case "service": invoke("open_service", { index: i }); break;
    case "np-resume": invoke("hide_menu", { resume: true }); break;
    case "np-close": await invoke("now_playing_close", { force: false }); note("Asked it to close"); break;
    case "np-force": note("Hold Y to force close"); break;
    case "win": invoke("focus_window", { hwnd: Number(n.dataset.hwnd) }); break;
    case "mouse": invoke("mouse_mode"); break;
    case "keyboard": invoke("open_keyboard"); break;
    case "volume": await refreshVolume(); openLayer("pop-volume", n); break;
    case "output": await refreshOutputs(); openLayer("pop-output", n); break;
    case "power": openLayer("pop-power", n); break;
    case "display": await refreshDisplays(); openLayer("pop-display", n); break;
    case "disp-main": changeDisplay("primary", n.dataset.id, n.dataset.name); break;
    case "disp-only": changeDisplay("only", n.dataset.id, n.dataset.name); break;
    case "disp-mode": changeDisplay(n.dataset.mode, "", ""); break;
    case "disp-hdr": {
      const ok = await invoke("set_hdr", { id: n.dataset.id, on: n.dataset.on !== "1" });
      await refreshDisplays(); ensureFocus(); note(ok ? "HDR changed" : "Couldn't change HDR");
      break;
    }
    case "disp-keep": dispCountdown(false); await invoke("keep_display"); closeLayer(); await refreshDisplays(); note("Display layout kept"); break;
    case "disp-revert": revertDisplay(); break;
    case "pair": btFound = []; renderBt(); openLayer("pair"); $("#bt-status").textContent = "Searching…";
      invoke("bt_scan", { on: true }).then(() => {}); break;
    case "mute": ui.volume = await invoke("set_mute", { muted: !(ui.volume && ui.volume.muted) }); renderVolume(); break;
    case "set-output": {
      const ok = await invoke("set_output", { id: n.dataset.id });
      await refreshOutputs(); note(ok ? "Sound output changed" : "Couldn't switch output");
      break;
    }
    case "sleep": closeLayer(); invoke("power_action", { action: "sleep" }); break;
    case "bt-pair": {
      $("#bt-status").textContent = "Pairing…";
      const res = await invoke("bt_pair", { id: n.dataset.id });
      $("#bt-status").textContent = res === "paired" ? "Paired. Searching for more…" : `Didn't pair (${res}). Try again.`;
      break;
    }
    case "wake-check": {
      $("#wake-out").textContent = "Checking…";
      const r = (await invoke("wake_report")) || { armed: [], programmable: [] };
      const usb = r.armed.filter((d) => /usb|hid|xbox|wireless|receiver/i.test(d));
      $("#wake-out").textContent = usb.length
        ? `Yes, these can wake this PC: ${usb.join(", ")}. Press the Home button on a controller using that receiver.`
        : r.programmable.some((d) => /usb|hid|receiver/i.test(d))
          ? "Not yet. A USB receiver here could wake the PC, but waking is switched off for it in Device Manager (Power Management tab). Built-in Bluetooth usually can't wake a sleeping PC."
          : "Probably not on this PC. Built-in Bluetooth usually can't wake a sleeping PC; a controller's USB receiver often can.";
      break;
    }
    case "dc-point": setPointer(true); break;
    case "dc-mute": invoke("discord_key", { what: "mute" }); break;
    case "dc-deafen": invoke("discord_key", { what: "deafen" }); break;
    case "dc-switcher": invoke("discord_key", { what: "switcher" }); break;
  }
  if (n.dataset.cast) invoke("open_cast", { kind: n.dataset.cast });
}

function back() {
  if (ui.layer === "ambient") return stopAmbient();
  if (ui.layer === "disp-confirm") return revertDisplay();
  if (ui.layer) return closeLayer();
  if (ui.mode === "pointer") return setPointer(false);
  if (ui.tab !== "home") return showTab("home");
  invoke("hide_menu", { resume: true });
}

// ---------- Hold-to-confirm (A on Restart and Shut down, Y to force close) ----------
function holdProgress(n, frac) {
  const ring = n && $(".hold-ring .fill", n);
  if (ring) ring.setAttribute("stroke-dasharray", `${(62.8 * frac).toFixed(1)} 62.8`);
  if (n && n.classList.contains("menu-item")) {
    let bar = $(".hold-bar", n);
    if (!bar) { bar = el("span", { class: "hold-bar" }); n.append(bar); }
    bar.style.width = (frac * 100).toFixed(0) + "%";
  }
  if (n && n.classList.contains("win-row")) n.style.boxShadow = frac > 0 ? `inset ${Math.round(frac * 560)}px 0 0 rgba(255,180,168,.18)` : "";
}
function holdTarget(b) {
  if (b === "a") return ui.focus && ui.focus.dataset.holdA ? ui.focus : null;
  if (b === "y") {
    if (ui.tab === "windows" && ui.focus && ui.focus.classList.contains("win-row")) return ui.focus;
    if (ui.tab === "home" && !ui.layer && ui.nowPlaying) return $('[data-act="np-force"]');
  }
  return null;
}
function onHold({ b, ms }) {
  const n = holdTarget(b);
  if (!n || ui.holdFired) return;
  const need = Number(n.dataset.holdA || n.dataset.holdY || 2000);
  holdProgress(n, Math.min(1, ms / need));
  if (ms >= need) {
    ui.holdFired = true;
    holdProgress(n, 0);
    if (n.dataset.act === "restart" || n.dataset.act === "shutdown") invoke("power_action", { action: n.dataset.act });
    else if (n.dataset.act === "np-force") invoke("now_playing_close", { force: true }).then((ok) => note(ok ? "Force closed" : "Couldn't force close it"));
    else if (n.classList.contains("win-row")) invoke("kill_window", { pid: Number(n.dataset.pid), hwnd: Number(n.dataset.hwnd), exe: n.dataset.exe || "" }).then((ok) => { note(ok ? "Force closed" : "Couldn't force close it"); setTimeout(refreshWindows, 400); });
  }
}
function onPadUp({ b, ms }) {
  const n = holdTarget(b);
  if (n) holdProgress(n, 0);
  // A short tap of Y on the Windows tab closes the window politely.
  if (b === "y" && !ui.holdFired && ms < 600 && n && n.classList.contains("win-row")) {
    invoke("close_window", { hwnd: Number(n.dataset.hwnd) });
    note("Asked it to close");
    setTimeout(refreshWindows, 1200);
  }
  if (b === "a" || b === "y") ui.holdFired = false;
}

// ---------- Controller input ----------
function onPad({ b }) {
  ui.idleSince = Date.now();
  document.body.classList.remove("calm");
  // While the on-screen keyboard is open, the controller belongs to it.
  if (ui.mode === "keyboard") return;
  if (ui.layer === "ambient") { stopAmbient(); return; }
  if (ui.mode === "pointer") {
    // In pointer mode only a few buttons reach the page; the rest drive the cursor.
    if (b === "b") setPointer(false);
    else if (b === "y") invoke("open_keyboard");
    else if (b === "lb") { setPointer(false); cycleTab(-1); }
    else if (b === "rb") { setPointer(false); cycleTab(1); }
    return;
  }
  switch (b) {
    case "up": case "down": case "left": case "right":
      if (ui.focus && ui.focus.id === "vol-row" && (b === "left" || b === "right")) {
        const lvl = Math.max(0, Math.min(100, ((ui.volume && ui.volume.level) || 0) + (b === "right" ? 5 : -5)));
        invoke("set_volume", { level: lvl }).then((v) => { if (v) { ui.volume = v; renderVolume(); } });
      } else move(b);
      break;
    case "a": activate(ui.focus); break;
    case "b": back(); break;
    case "x":
      if (ui.tab === "windows" && ui.focus && ui.focus.dataset.hwnd) { invoke("minimize_window", { hwnd: Number(ui.focus.dataset.hwnd) }); note("Minimized"); }
      break;
    case "lb": if (!ui.layer || ui.layer.startsWith("pop-")) cycleTab(-1); break;
    case "rb": if (!ui.layer || ui.layer.startsWith("pop-")) cycleTab(1); break;
    case "lt": case "rt": break;
    case "start": case "back": break;
  }
}

// ---------- Events from Rust ----------
listen("pad", onPad);
listen("pad-hold", onHold);
listen("pad-up", onPadUp);
listen("controllers", (list) => { ui.controllers = list || []; renderControllers(); });
listen("now-playing", (np) => { ui.nowPlaying = np; renderLive(); });
listen("mode", ({ mode }) => {
  ui.mode = mode;
  // Show the cursor whenever the stick drives it (Discord pointer or mouse mode).
  document.body.classList.toggle("pointer", mode === "pointer" || mode === "mouse");
  document.body.classList.toggle("asleep", mode === "hidden" || mode === "mouse");
  if (mode === "hidden" || mode === "mouse") Motion.menuOut();
  else if (mode === "menu") Motion.menuIn();
});
listen("goto", ({ tab }) => showTab(tab));
listen("bt-devices", (list) => { btFound = list || []; renderBt(); });
listen("shown", () => {
  Motion.menuIn();
  ui.idleSince = Date.now();
  if (ui.layer === "ambient") stopAmbient();
  refreshVolume(); refreshOutputs(); refreshDisplays(); loadPins();
  if (ui.tab === "windows") refreshWindows();
  if (ui.tab === "discord") placeDiscord();
  ensureFocus();
});

// Mouse and touch still work, for anyone who reaches for them.
document.addEventListener("click", (e) => {
  const n = e.target.closest(".f");
  if (n) { setFocus(n); activate(n); }
  const p = e.target.closest(".place");
  if (p) showTab(p.dataset.tab);
});

// ---------- Start ----------
(async function start() {
  fit();
  const s = (await invoke("get_state")) || {};
  ui.controllers = s.controllers || [];
  ui.nowPlaying = s.nowPlaying || null;
  ui.ambientMinutes = s.ambientMinutes ?? 10;
  $("#cast-title").textContent = `Cast to ${s.pcName || "this PC"}`;
  renderControllers(); renderLive();
  await loadPins();
  refreshVolume(); refreshOutputs();
  tick(); setInterval(tick, 10000);
  ensureFocus();
})();
listen("note", ({ text }) => note(text));
listen("services-changed", () => loadServices());
listen("display-reverted", async () => {
  dispCountdown(false);
  if (ui.layer === "disp-confirm") closeLayer();
  await refreshDisplays();
  note("No answer, so the display went back");
});
