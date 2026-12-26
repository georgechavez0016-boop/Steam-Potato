// Home tab: controller capsules, Now Playing, pinned tiles, the Couch hills backdrop and ambient mode.
"use strict";

// ---------- Status capsules: one per controller, its type as an outline ----------
// Our own generic outlines (static strings, no company logos), viewBox 0 0 64 44.
// num = where the player number sits inside.
const PAD_SHAPES = {
  xbox: { body: "M15 6C21 4 26 7 32 7S43 4 49 6C55 8 59 17 61.5 29C63 37 59 42 53.5 40C49.5 38.5 46 33 42.5 31H21.5C18 33 14.5 38.5 10.5 40C5 42 1 37 2.5 29C5 17 9 8 15 6Z", extra: "", num: [32, 27.5] },
  playstation: { body: "M11 7H53C57.5 7 59.5 10 60.5 16L63 34C63.8 40 59.5 43 55.5 41C52 39.2 49.5 34 46.5 31H17.5C14.5 34 12 39.2 8.5 41C4.5 43 .2 40 1 34L3.5 16C4.5 10 6.5 7 11 7Z", extra: '<rect x="25" y="7" width="14" height="4" rx="1"/>', num: [32, 29.5] },
  switch: { body: "M20 5H11A9 9 0 0 0 2 14V30A9 9 0 0 0 11 39H20ZM44 5H53A9 9 0 0 1 62 14V30A9 9 0 0 1 53 39H44Z", extra: '<rect x="22.5" y="5" width="19" height="34" rx="2"/>', num: [32, 28] },
  steam: { body: "M12 5H52C57 5 60 9 61.5 17L63 33C63.6 39.5 59 43 54.5 40.5C51.5 38.8 49 35 47 33H17C15 35 12.5 38.8 9.5 40.5C5 43 .4 39.5 1 33L2.5 17C4 9 7 5 12 5Z", extra: '<circle cx="13" cy="12.5" r="3.5"/><circle cx="51" cy="12.5" r="3.5"/><rect x="7" y="19" width="12" height="11" rx="3"/><rect x="45" y="19" width="12" height="11" rx="3"/>', num: [32, 28] },
  generic: { body: "M18 8H46A16 16 0 0 1 46 40H18A16 16 0 0 1 18 8Z", extra: "", num: [32, 30.5] },
};
// The outline takes the battery colour: green, amber when low, grey when wired.
function padOutline(p) {
  const s = PAD_SHAPES[p.kind] || PAD_SHAPES.generic;
  const known = !p.wired && p.battery >= 0;
  const colour = !known ? "#B8C1CC" : p.battery < 20 && !p.charging ? "#F2B544" : "#6FD08C";
  const svg = `<svg class="pad-outline" width="80" height="55" viewBox="0 0 64 44" style="overflow:visible">` +
    `<g fill="none" stroke="${colour}" stroke-width="2.6" stroke-linejoin="round"><path d="${s.body}"/>${s.extra}</g>` +
    `<text x="${s.num[0]}" y="${s.num[1]}" text-anchor="middle" font-size="18" font-weight="700" fill="#E9EDF2" font-family="Inter">${Number(p.player) | 0}</text></svg>`;
  const w = el("span"); w.innerHTML = svg; return w.firstElementChild;
}
const KIND_NAMES = { xbox: "Xbox-style controller", playstation: "PlayStation controller", switch: "Switch controller", steam: "Steam Controller", generic: "controller" };
function capsule(p) {
  const low = p.battery >= 0 && p.battery < 20 && !p.charging && !p.wired;
  const pct = el("span", { class: "pct" });
  if (p.wired || p.battery < 0) pct.append(icon("plug"), "Wired");
  else { if (p.charging) pct.append(icon("bolt")); pct.append(`${p.battery}%`); }
  const c = el("span", { class: "capsule" + (low ? " low" : "") }, padOutline(p), pct);
  c.setAttribute("aria-label", `${KIND_NAMES[p.kind] || "controller"}, player ${p.player}, ${p.wired ? "wired" : p.battery + " percent"}`);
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

// ---------- Network status capsule ----------
const NET_ICONS = {
  wifi: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="19.5" r="1.4" fill="currentColor" stroke="none"/></svg>',
  ethernet: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="14" rx="2"/><path d="M8 18v3M16 18v3M7 9h2v4H7zM11 9h2v4h-2zM15 9h2v4h-2z"/></svg>',
  off: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M2 2l20 20"/><path d="M8.5 16.5a5 5 0 0 1 7 0"/><path d="M5 12.8a10 10 0 0 1 5.1-2.5"/><path d="M16.5 10.9a10 10 0 0 1 2.5 1.9"/><circle cx="12" cy="19.5" r="1.4" fill="currentColor" stroke="none"/></svg>',
};
let netSeq = 0;
function renderNetwork(st) {
  const box = $("#net-status");
  if (!box || !st) return;
  const state = st.state || "offline";
  const kind = st.kind || "none";
  const name = (st.name || "").trim();
  const ic = state === "offline" ? NET_ICONS.off : kind === "ethernet" ? NET_ICONS.ethernet : NET_ICONS.wifi;
  const text = state === "offline" ? "Offline"
    : state === "no_internet" ? (name ? `${name} · No internet` : "No internet")
    : name || (kind === "ethernet" ? "Ethernet" : "Online");
  box.className = "capsule net" + (state === "no_internet" ? " warn" : state === "offline" ? " off" : "");
  const s = el("span"); s.innerHTML = ic;
  box.replaceChildren(s.firstElementChild, el("span", { class: "net-name" }, text));
  box.setAttribute("aria-label", state === "offline" ? "Network offline"
    : state === "no_internet" ? `Connected to ${name || kind}, no internet`
    : `Connected to ${text}`);
  box.hidden = false;
}
async function refreshNetwork() {
  const seq = ++netSeq;
  const st = await invoke("network_status");
  if (seq === netSeq && st) renderNetwork(st);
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
  // No game or app running: music from another app gets the card (George's pick, #42).
  if (!np && ui.media) return renderMedia(box);
  clearInterval(mediaTimer);
  mediaTimer = 0;
  const wasInLive = ui.focus && box.contains(ui.focus);
  const wasAct = wasInLive ? ui.focus.dataset.act : null;
  const shouldFocus = ui.tab === "home" && !ui.layer && (wasInLive || !ui.focus || !ui.focus.isConnected);
  if (!np) {
    box.className = "live idle";
    box.replaceChildren("Nothing running yet. Pick something below.");
    if (shouldFocus) { ui.focus = null; ensureFocus(); }
    return;
  }
  box.className = "live";
  const art = el("div", { class: "live-art" });
  if (np.tint && np.tint !== "#263042") art.style.background = np.tint;
  if (np.icon) art.append(el("img", { src: np.icon, alt: "" }));
  const force = el("button", { class: "pill danger f", "data-act": "np-force", "data-hold-y": "2000" }, holdRing(), el("span", {}, "Hold ", el("b", { "data-btn": "y" }, "Y"), ": force close"));
  box.replaceChildren(art, el("div", { class: "live-body" },
    el("span", { class: "live-tag" }, "Now playing"),
    el("span", { class: "live-title" }, np.title),
    el("span", { class: "live-sub" }, fmtSince(np.since_secs)),
    el("div", { class: "live-actions" },
      el("button", { class: "pill primary f", "data-act": "np-resume" }, "Resume"),
      el("button", { class: "pill f", "data-act": "np-close" }, "Close"),
      force)));
  applyGlyphs(box);
  if (shouldFocus) {
    const again = wasAct && $(`[data-act="${wasAct}"].f`, box);
    ui.focus = null;
    if (again) setFocus(again); else ensureFocus();
  }
}
// ---------- Music and other media (#42) ----------
// Our own drawings (static strings, never data from outside).
const MEDIA_ICONS = {
  prev: '<svg width="30" height="30" viewBox="0 0 24 24" fill="#E9EDF2"><path d="M6 5h2v14H6zM20 5v14L9 12z"/></svg>',
  next: '<svg width="30" height="30" viewBox="0 0 24 24" fill="#E9EDF2"><path d="M16 5h2v14h-2zM4 5v14l11-7z"/></svg>',
  pause: '<svg width="26" height="26" viewBox="0 0 24 24" fill="#0D1117"><path d="M6 4h4v16H6zM14 4h4v16h-4z"/></svg>',
  play: '<svg width="28" height="28" viewBox="0 0 24 24" fill="#0D1117"><path d="M7 4v16l13-8z"/></svg>',
  bars: '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M4 10v4M9 6v12M14 9v6M19 7v10"/></svg>',
};
function mediaIcon(name) { const s = el("span"); s.innerHTML = MEDIA_ICONS[name]; return s.firstElementChild; }
let mediaTimer = 0;
const fmtTime = (t) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;
// Where the track is now: the app's position plus the time since it was read.
function mediaPos(m) {
  if (m.position < 0) return -1;
  const p = m.position + (m.playing ? (Date.now() - m.sent_ms) / 1000 : 0);
  return Math.min(p, m.duration > 0 ? m.duration : p);
}
function renderMedia(box) {
  const m = ui.media;
  const wasInLive = ui.focus && box.contains(ui.focus);
  const had = wasInLive ? ui.focus.dataset.act : null;
  const shouldFocus = ui.tab === "home" && !ui.layer && (wasInLive || !ui.focus || !ui.focus.isConnected);
  box.className = "live media";
  const art = el("div", { class: "live-art media-art" });
  if (m.art) art.append(el("img", { src: m.art, alt: "" }));
  else art.append(el("span", { class: "letter" }, (m.app || "?").slice(0, 1).toUpperCase()));
  const body = el("div", { class: "live-body" },
    el("span", { class: "live-tag" + (m.playing ? "" : " paused") }, mediaIcon("bars"), `${m.playing ? "Playing" : "Paused"} on ${m.app}`),
    el("span", { class: "live-title" }, m.title),
    el("span", { class: "media-sub" }, [m.artist, m.album].filter(Boolean).join(" · ")));
  if (m.duration > 0) {
    body.append(el("div", { class: "media-prog" }, el("span", { id: "media-pos" }, fmtTime(mediaPos(m))),
      el("div", { class: "media-track" }, el("div", { class: "media-fill", id: "media-fill" })), el("span", {}, fmtTime(m.duration))));
  }
  const btn = (act, ico, on, extra = "") => el("button", { class: `media-btn${extra}${on ? " f" : " off"}`, "data-act": act, "aria-label": act.slice(6) }, mediaIcon(ico));
  body.append(el("div", { class: "media-actions" },
    btn("media-prev", "prev", m.can_prev),
    btn("media-toggle", m.playing ? "pause" : "play", m.can_play_pause, " play"),
    btn("media-next", "next", m.can_next),
    el("button", { class: "pill f", "data-act": "media-open" }, `Open ${m.app}`)));
  box.replaceChildren(art, body);
  tickMedia();
  syncMediaTimer();
  $("#legend-media").hidden = false;
  if (shouldFocus) {
    const n = had && $(`[data-act="${had}"].f`, box);
    ui.focus = null;
    if (n) setFocus(n); else ensureFocus();
  }
}
function syncMediaTimer() {
  clearInterval(mediaTimer);
  mediaTimer = 0;
  const m = ui.media;
  if (m && !ui.nowPlaying && m.playing && m.duration > 0 && ui.tab === "home" && ui.mode === "menu") {
    tickMedia();
    mediaTimer = setInterval(tickMedia, 1000);
  }
}
function tickMedia() {
  const m = ui.media, f = $("#media-fill");
  if (!m || !f) return;
  const p = mediaPos(m);
  f.style.width = `${(100 * p / m.duration).toFixed(2)}%`;
  $("#media-pos").textContent = fmtTime(p);
}
// A new "media" message from Windows (null when nothing plays).
function setMedia(m) {
  ui.media = m && m.title ? m : null;
  $("#legend-media").hidden = !ui.media;
  if (!ui.nowPlaying) renderLive();
}
async function refreshMedia() { setMedia(await invoke("media_now")); }
// Play/pause/skip from the card or the shortcuts, then show the result quickly.
async function mediaControl(what) {
  if (!ui.media) return;
  const ok = await invoke("media_control", { what });
  if (!ok) note(`${ui.media ? ui.media.app : "The player"} didn't take that`);
  setTimeout(refreshMedia, 350);
}

function tile(t, i, kind) {
  const face = el("span", { class: "tile-face" });
  face.style.background = t.tint || "#1F2733";
  if (t.icon) face.append(el("img", { src: t.icon, alt: "" }));
  else face.append(el("span", { class: "letter" }, (t.name || "?").slice(0, 1).toUpperCase()));
  if (t.mouse) face.append(el("span", { class: "mouse-badge", title: "Opens in Mouse mode" }, icon("badge")));
  return el("button", { class: "tile f", "data-act": kind, "data-index": String(i) }, face, el("span", { class: "tile-name" }, t.name));
}
// The last square on Home: opens the app picker.
function addTile() {
  return el("button", { class: "tile add f", "data-act": "pin-add" },
    el("span", { class: "tile-face" }, icon("plus")), el("span", { class: "tile-name" }, "Pin an app"));
}
// Which Home tile to keep the focus on when the tiles are redrawn.
function tileKey(n) { return n && (n.dataset.act === "pin-add" ? "add" : n.dataset.index); }
function findTile(key, box = $("#pins")) {
  const tiles = $$(".tile", box);
  return key === "add" ? $('[data-act="pin-add"]', box) : $(`[data-index="${key}"]`, box) || tiles[tiles.length - 1];
}
async function loadPins(focusKey) {
  const pins = (await invoke("pin_tiles")) || [];
  const box = $("#pins");
  const was = ui.layer ? ui.lastFocus.home : ui.focus;
  const key = focusKey ?? (was && box.contains(was) ? tileKey(was) : null);
  box.replaceChildren(...pins.map((t, i) => tile(t, i, "pin")), addTile());
  if (key != null) {
    // Under a sheet, only remember it; the focus comes back when the sheet closes.
    if (ui.layer) ui.lastFocus.home = findTile(key, box);
    else { ui.focus = null; setFocus(findTile(key, box)); }
  }
  ensureFocus();
}
function tick() {
  const now = new Date();
  const time = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }).replace(/\s?[AP]M$/i, "");
  const date = now.toLocaleDateString([], { weekday: "long", month: "long", day: "numeric" });
  $("#time").textContent = time; $("#date").textContent = date;
  $("#amb-time").textContent = time; $("#amb-date").textContent = date;
  renderScene(now);
  refreshNetwork();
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
  const url = String(ambientArt[ambientIdx++ % ambientArt.length]).replace(/["\\\n\r()]/g, encodeURIComponent);
  on.style.backgroundImage = `url("${url}")`;
  on.classList.add("show"); off.classList.remove("show");
}
onLayerClose("ambient", () => { clearInterval(ambientTimer); ambientTimer = null; });
function stopAmbient() { clearInterval(ambientTimer); ambientTimer = null; closeLayer(); }

// ---------- Pin an app ----------
// A full-screen sheet of Start-menu apps (and any of our own pins that were
// taken off). Icons load a few at a time so the sheet opens straight away.
let pickToken = 0;
async function openPicker() {
  const token = ++pickToken;
  $("#pick-list").replaceChildren(el("div", { class: "empty-note" }, "Reading your apps…"));
  openLayer("pin-picker");
  const apps = (await invoke("pickable_apps")) || [];
  if (token !== pickToken || ui.layer !== "pin-picker") return;
  $("#pick-list").replaceChildren(...(apps.length ? apps.map(pickItem) : [el("div", { class: "empty-note" }, "No apps found in the Start menu.")]));
  ui.focus = null; ensureFocus();
  loadPickIcons($$("#pick-list .pick"), token);
}
function pickItem(a) {
  const face = el("span", { class: "pick-face" }, el("span", { class: "letter" }, (a.name || "?").slice(0, 1).toUpperCase()));
  const n = el("button", { class: "pick f" + (a.pinned ? " pinned" : ""), "data-act": "pick", "data-id": a.id },
    face, el("span", { class: "pick-name" }, a.name));
  if (a.pinned) n.append(el("span", { class: "pick-tag" }, "On Home"));
  return n;
}
async function loadPickIcons(items, token) {
  for (let i = 0; i < items.length; i += 12) {
    const batch = items.slice(i, i + 12);
    const icons = (await invoke("pickable_icons", { ids: batch.map((n) => n.dataset.id) })) || [];
    if (token !== pickToken || ui.layer !== "pin-picker") return;
    batch.forEach((n, j) => {
      const ic = icons[j];
      if (!ic || !ic.png) return;
      const face = $(".pick-face", n);
      face.replaceChildren(el("img", { src: ic.png, alt: "" }));
      if (ic.tint) face.style.background = ic.tint;
    });
  }
}
async function pickApp(n) {
  if (n.classList.contains("pinned")) { note("Already on Home"); return; }
  const name = $(".pick-name", n).textContent;
  if (!(await invoke("pin_app", { id: n.dataset.id }))) { note("Couldn't pin that one"); return; }
  n.classList.add("pinned"); n.append(el("span", { class: "pick-tag" }, "On Home"));
  await loadPins();
  note(`Pinned ${name} to Home`);
}
// X on a Home tile takes it off Home.
async function unpinFocused() {
  const n = ui.focus;
  if (ui.tab !== "home" || ui.layer || !n || n.dataset.act !== "pin") return;
  const name = await invoke("unpin", { index: Number(n.dataset.index) });
  if (name == null) return;
  // Land on the tile that moved into its place.
  await loadPins(n.dataset.index);
  note(`Took ${name} off Home. Pin an app brings it back.`);
}

// Y on a Home tile: switch "open in Mouse mode" for that app.
async function toggleTileMouse(n) {
  const on = await invoke("toggle_pin_mouse", { index: Number(n.dataset.index) });
  if (on == null) return;
  await loadPins(n.dataset.index);
  note(on ? "Opens in Mouse mode: the controller drives the pointer" : "Opens normally: the controller goes to the app");
}
