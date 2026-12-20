// Home tab: controller capsules, Now Playing, pinned tiles, the Couch hills backdrop and ambient mode.
"use strict";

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
  ui.focus = null;
  ensureFocus();
}
function tile(t, i, kind) {
  const face = el("span", { class: "tile-face", style: `background:${t.tint || "#1F2733"}` });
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
  on.style.backgroundImage = `url("${ambientArt[ambientIdx++ % ambientArt.length]}")`;
  on.classList.add("show"); off.classList.remove("show");
}
function stopAmbient() { clearInterval(ambientTimer); closeLayer(); }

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
