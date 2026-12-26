// Options (a tap of Start), and the Settings and Help page.
"use strict";

// ---------- Options panel ----------
// What had the focus when Start was tapped; its options go at the top.
let optTarget = null;
let optSeq = 0;

async function openOptions() {
  const seq = ++optSeq;
  optTarget = ui.focus;
  const box = $("#opt-context");
  box.replaceChildren(...optionsFor(optTarget));
  applyGlyphs(box);
  let steamOn = false;
  try { steamOn = !!(await invoke("steam_running")); } catch {}
  if (seq !== optSeq || isAsleep() || !canSwitchTab()) return;
  const closeBtn = $("#opt-close-steam");
  if (closeBtn) closeBtn.hidden = !steamOn;
  openLayer("options");
  document.body.classList.add("opt-open");
}
function closeOptions() { optSeq++; document.body.classList.remove("opt-open"); }

function optItem(label, act, aside) {
  return el("button", { class: "menu-item f", "data-act": act }, label, aside ? el("span", { class: "aside" }, aside) : null);
}
function optionsFor(n) {
  if (!n) return [];
  if (ui.tab === "home" && n.dataset.act === "pin") {
    const name = $(".tile-name", n)?.textContent || "This app";
    const mouseOn = !!$(".mouse-badge", n);
    const count = $$('#pins [data-act="pin"]').length;
    const items = [el("h3", {}, name), optItem("Open in Mouse mode", "opt-mouse", mouseOn ? "On" : "Off")];
    if (count > 1) items.push(optItem("Move tile", "opt-move", "◀ ▶"));
    items.push(optItem("Unpin", "opt-unpin"));
    return items;
  }
  if (ui.tab === "windows" && n.classList.contains("win-row")) {
    const name = $(".t", n)?.textContent || "This window";
    return [el("h3", {}, name), optItem("Switch to it", "opt-win-switch"), optItem("Minimize", "opt-win-min"), optItem("Close window", "opt-win-close")];
  }
  return [];
}

// Index of the tile the options panel is about.
const optIndex = () => Number(optTarget && optTarget.dataset.index);

Object.assign(ACTIONS, {
  "opt-mouse": async (n) => {
    const on = await invoke("toggle_pin_mouse", { index: optIndex() });
    if (on == null) return;
    $(".aside", n).textContent = on ? "On" : "Off";
    await loadPins(String(optIndex()));
    optTarget = findTile(String(optIndex()));
  },
  "opt-move": () => note(`Press left or right to move it`),
  "opt-unpin": async () => {
    closeLayer();
    setFocus(optTarget);
    await unpinFocused();
  },
  "opt-win-switch": () => { closeLayer(); invoke("focus_window", { hwnd: Number(optTarget.dataset.hwnd) }); },
  "opt-win-min": () => { closeLayer(); setFocus(optTarget); minimizeFocused(); },
  "opt-win-close": () => {
    closeLayer();
    invoke("close_window", { hwnd: Number(optTarget.dataset.hwnd) });
    note("Asked it to close");
    setTimeout(refreshWindows, 1200);
  },
  "close-steam": async () => {
    closeLayer();
    note("Closing Steam…");
    const ok = await invoke("close_steam");
    note(ok ? "Steam closed" : "Couldn't close Steam");
  },
  "open-settings": () => openSettings("controller"),
  "open-help": () => openSettings("buttons"),
  "copy-diag": () => copyDiagnostics(),
  "set-section": (n) => { showSection(n.dataset.section); focusPane(); },
  "set-toggle": (n) => changeSetting(n, 1),
  "set-step": (n) => changeSetting(n, 1),
  "help-pair": () => { closeLayer(); openPairing(); },
  "help-wake": () => helpWakeCheck(),
  "help-dns": async () => {
    const out = $("#dns-out");
    if (!out) return;
    out.textContent = "Flushing…";
    const ok = await invoke("flush_dns");
    if (out.isConnected) out.textContent = ok ? "Done. Rejoin the call in the Discord tab." : "That didn't work. Try it from Command Prompt.";
  },
  "help-copy": () => copyDiagnostics(),
});

// Left and right on "Move tile" move the tile along Home.
async function moveTile(step) {
  const to = await invoke("move_pin", { index: optIndex(), step });
  if (to == null) return;
  await loadPins(String(to));
  optTarget = findTile(String(to));
}

async function copyDiagnostics() {
  // The clipboard is written in Rust: WebView2 refuses page clipboard writes
  // unless the page has keyboard focus, which controller presses don't give it.
  const ok = await invoke("copy_diagnostics");
  note(ok ? "Diagnostics copied. Paste them into your bug report." : "Couldn't copy to the clipboard");
}

// ---------- Settings and Help ----------
const LEVELS = {
  combo: [
    { v: ["back", "start"], label: "Back + Start" },
    { v: ["lb", "rb", "start"], label: "Bumpers + Start" },
    { v: ["back", "rb"], label: "Back + right bumper" },
    { v: ["ls", "rs"], label: "Click both sticks" },
  ],
  combo_hold_ms: [300, 400, 500, 700, 1000, 1500].map((v) => ({ v, label: `${v / 1000} s` })),
  mouse_speed: [{ v: 12, label: "Slowest" }, { v: 17, label: "Slow" }, { v: 22, label: "Medium" }, { v: 28, label: "Fast" }, { v: 35, label: "Fastest" }],
  haptic_gain: [{ v: -12, label: "Faint" }, { v: -8, label: "Softer" }, { v: -4, label: "Soft" }, { v: 0, label: "Full" }],
  low_battery_percent: [{ v: 0, label: "Off" }, ...[10, 15, 20, 25, 30].map((v) => ({ v, label: `Below ${v}%` }))],
  theme: [{ v: "glass", label: "Frosted glass" }, { v: "classic", label: "Classic" }, { v: "blocks", label: "Bold colour blocks" }],
  ambient_minutes: [{ v: 0, label: "Off" }, ...[5, 10, 15, 30, 60].map((v) => ({ v, label: `After ${v} min` }))],
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// The level nearest the current value, so a hand-edited config.json still shows something sensible.
function levelIndex(key, value) {
  const list = LEVELS[key];
  const exact = list.findIndex((l) => same(l.v, value));
  if (exact >= 0 || typeof value !== "number") return exact;
  let best = 0;
  list.forEach((l, i) => { if (Math.abs(l.v - value) < Math.abs(list[best].v - value)) best = i; });
  return best;
}

const SECTIONS = [
  { group: "Settings" },
  { id: "controller", label: "Controller" },
  { id: "alerts", label: "Alerts" },
  { id: "home", label: "Home and startup" },
  { group: "Help" },
  { id: "setup", label: "Welcome setup" },
  { id: "buttons", label: "Buttons" },
  { id: "steam", label: "Steam setup" },
  { id: "wake", label: "Wake from sleep" },
  { id: "discord", label: "Discord voice" },
  { id: "about", label: "About and diagnostics" },
];

let settings = null;
let section = "controller";

async function openSettings(which) {
  closeOptions();
  settings = (await invoke("get_settings")) || {};
  const rail = $("#set-rail");
  rail.replaceChildren(...SECTIONS.map((s) => s.group
    ? el("h3", {}, s.group)
    : el("button", { class: "rail-item f", "data-act": "set-section", "data-section": s.id }, s.label)));
  for (const n of $$(".rail-item", rail)) n.addEventListener("focusin-pad", () => showSection(n.dataset.section));
  openLayer("settings");
  showSection(which);
  setFocus($(`.rail-item[data-section="${which}"]`));
}

function focusPane() {
  const first = $$(".f", $("#set-pane"))[0];
  if (first) setFocus(first);
}
const inPane = () => ui.focus && $("#set-pane").contains(ui.focus);

function row(key, title, sub, kind) {
  const val = el("span", { class: "val" });
  const n = el("button", { class: "srow f", "data-act": kind === "toggle" ? "set-toggle" : "set-step", "data-key": key },
    el("div", {}, title, sub ? el("small", {}, sub) : null), val);
  paintRow(n);
  return n;
}
function paintRow(n) {
  const key = n.dataset.key, v = settings[key], val = $(".val", n);
  if (n.dataset.act === "set-toggle") {
    val.replaceChildren(el("span", { class: "sw" + (v ? " on" : "") }));
  } else {
    const i = levelIndex(key, v);
    const label = i >= 0 ? LEVELS[key][i].label : String(v);
    val.replaceChildren(el("span", { class: "ch" }, "◀"), label, el("span", { class: "ch" }, "▶"));
  }
}

// A on a toggle flips it; left and right (or A, forward) step through a row's levels.
async function changeSetting(n, step) {
  const key = n.dataset.key;
  let value;
  if (n.dataset.act === "set-toggle") value = !settings[key];
  else {
    const list = LEVELS[key];
    const i = levelIndex(key, settings[key]);
    const next = Math.min(list.length - 1, Math.max(0, (i < 0 ? 0 : i) + step));
    if (next === i) return;
    value = list[next].v;
  }
  const res = await invoke("set_setting", { key, value });
  if (!res) return;
  settings = res;
  paintRow(n);
  if (key === "ambient_minutes") ui.ambientMinutes = value;
  if (key === "theme") applyTheme(value);
  if (key === "combo") note(`Hold ${LEVELS.combo[levelIndex("combo", value)].label} to open the menu from now on`);
  if (key === "start_with_windows") note(value ? "Starts with Windows" : "Won't start with Windows. Open it from the Start menu.");
}

function showSection(id) {
  section = id;
  $$(".rail-item").forEach((n) => n.classList.toggle("cur", n.dataset.section === id));
  const pane = $("#set-pane");
  const label = SECTIONS.find((s) => s.id === id)?.label || "";
  pane.replaceChildren(el("h2", {}, label), ...SECTION_BODY[id]());
  pane.scrollTop = 0;
  applyGlyphs(pane);
  const help = SECTIONS.findIndex((s) => s.id === id) > SECTIONS.findIndex((s) => s.group === "Help");
  // While the settings file couldn't be read, the first change writes the
  // defaults over it, so say so where changes are made (a copy is kept).
  const broken = !help && settings && settings.config_error;
  $("#set-sub").textContent = help ? "Fixes for common snags"
    : broken ? `Settings file had a mistake. ${settings.config_error} A change here replaces it (copy kept in config.broken.json).`
    : "Changes save right away";
  const foot = $("#set-foot");
  foot.replaceChildren(...[
    el("span", {}, el("b", { "data-btn": "a" }, "A"), help ? "Open" : "Change"),
    help ? null : el("span", {}, "◀ ▶ Adjust"),
    el("span", {}, el("b", { "data-btn": "lb" }, "LB"), el("b", { "data-btn": "rb" }, "RB"), "Section"),
    el("span", {}, el("b", { "data-btn": "b" }, "B"), "Back"),
  ].filter(Boolean));
  applyGlyphs(foot);
}

// A help card: title, text, optional numbered steps, an optional button.
function tip(title, text, steps, button) {
  const n = el("div", { class: "tip" }, el("b", {}, title));
  if (text) n.append(el("div", {}, text));
  if (steps) n.append(el("ol", {}, ...steps.map((s) => el("li", {}, s))));
  if (button) {
    n.append(el("button", { class: "pill f", "data-act": button.act }, button.label));
    if (button.out) n.append(el("div", { class: "out", id: button.out }));
  }
  return n;
}
// Cards with no button still take the focus, so the page can be read with the D-pad.
function readable(n) { if (!$(".f", n)) n.classList.add("f"); return n; }

const SECTION_BODY = {
  controller: () => [
    row("combo", "Menu button combo", "Hold these together anywhere to open or hide the menu"),
    row("combo_hold_ms", "Hold time", "How long to hold the combo"),
    row("mouse_speed", "Pointer speed", "How fast the stick moves the mouse in Mouse mode"),
    row("haptics", "Steam Controller clicks", "Small taps in the trackpads as you move around", "toggle"),
    row("haptic_gain", "Click strength", "You'll feel each change"),
  ],
  alerts: () => [
    row("low_battery_percent", "Low battery warning", "A pop-up when a controller runs low, even in games"),
    row("mode_toasts", "Mode pop-ups", "A short note naming the control mode when it changes", "toggle"),
  ],
  home: () => [
    row("theme", "Theme", "How the menu looks. Changes right away"),
    row("ambient_minutes", "Ambient mode", "Full-screen art and clock when Home sits idle"),
    row("start_with_windows", "Start with Windows", "Opens the menu when you sign in", "toggle"),
    readable(tip("Home tiles", "On a Home tile, tap Start for its options: Mouse mode, Move and Unpin. Pin an app adds more.")),
  ],
  setup: () => [
    tip("Run setup again", "The five first-run steps: the buttons, the Steam fixes, Mouse mode and keyboard, and your Home tiles.", null, { act: "help-setup", label: "Start setup" }),
  ],
  buttons: () => [
    readable(tip("Open or hide the menu", `Hold ${comboLabel()} from anywhere, even in a game.`)),
    readable(tip("Options", "Tap Start for options on what you're on, plus Settings and Help.")),
    readable(tip("Getting around", null, [
      `D-pad or left stick moves. ${btnName("a")} opens, ${btnName("b")} goes back.`,
      `Bumpers (${btnName("lb")}/${btnName("rb")}) switch between Home, Windows, Discord and Watch.`,
      `${btnName("y")} on a Home tile: open it in Mouse mode or not. ${btnName("x")} unpins.`,
      `Mouse mode: stick or trackpad moves the pointer, ${btnName("a")} clicks, ${btnName("x")} right-clicks, ${btnName("y")} keyboard, ${btnName("b")} back to the menu.`,
    ])),
  ],
  steam: () => [
    steamFixRow(),
    readable(tip("Right stick moves the mouse in Mouse mode", "With Steam running, its Desktop Layout maps the right stick to the mouse in other windows. The switch above fixes it, or by hand:", [
      "Steam > Settings > Controller > Desktop Layout > Edit",
      "Joysticks > Right Joystick > Behavior: pick None at the top of the list (or Scroll Wheel). The trackpads keep working.",
    ])),
    readable(tip("\"Action Set Activated\" pop-ups", "Holding Start is a long-press in Steam's Desktop Layout, so holding the menu combo flips Steam's action set. It's harmless. The switch above fixes it, or by hand:", [
      "Steam > Settings > Controller > Desktop Layout > Edit",
      "Remove the Start button's long-press action, or pick a combo without Start in Settings > Controller.",
    ])),
  ],
  wake: () => [
    tip("Can my controller wake this PC?", "A controller's USB receiver or dongle usually can. Built-in Bluetooth usually can't.", null, { act: "help-wake", label: "Check this PC", out: "help-wake-out" }),
    readable(tip("Turning it on", null, [
      "Device Manager > the receiver > Properties > Power Management: tick Allow this device to wake the computer.",
      "In the BIOS, turn on USB wake and turn ErP off, so USB keeps power during sleep.",
      "Bluetooth: if the wake options are greyed out, that adapter can't do it. Use a USB receiver or another adapter.",
    ])),
    tip("Pair a controller", null, null, { act: "help-pair", label: "Open Pair" }),
  ],
  discord: () => [
    tip("Voice stuck on \"DTLS Connecting\"", "If it does the same in a normal browser, it's the PC's network, not Steamed Potato. Flushing the DNS cache fixed it on George's PC. If not, try with any VPN off.", null, { act: "help-dns", label: "Flush DNS now", out: "dns-out" }),
  ],
  about: () => [
    readable(tip(`Steamed Potato ${settings.version || ""}`.trim(), `Settings file: ${settings.config_path || "%APPDATA%\\SteamedPotato\\config.json"}`)),
    row("update_check", "Check for updates", "Looks on GitHub every few hours and asks before installing", "toggle"),
    tip("Updates", "New versions come from the project's GitHub releases. Nothing installs until you say so.", null, { act: "upd-check", label: "Check now", out: "upd-out" }),
    tip("Copy diagnostics", "Copies versions, controllers, settings and the latest log lines, to paste into a bug report. App and window names only, nothing you typed.", null, { act: "help-copy", label: "Copy diagnostics" }),
  ],
};

function comboLabel() {
  const combo = settings && settings.combo;
  if (!combo || !combo.length) return "Back + Start";
  const i = levelIndex("combo", combo);
  return i >= 0 ? LEVELS.combo[i].label : combo.join(" + ");
}

async function helpWakeCheck() {
  // Reuse the Pair screen's check; it writes to #wake-out.
  await wakeCheck();
  const out = $("#help-wake-out");
  if (out) out.textContent = $("#wake-out").textContent;
}

// ---------- Buttons while these are open ----------
// Returns true when the press was used here.
function settingsPad(b) {
  if (ui.layer === "options") {
    const moving = ui.focus && ui.focus.dataset.act === "opt-move";
    if (moving && (b === "left" || b === "right")) { moveTile(b === "right" ? 1 : -1); return true; }
    if (b === "start") { closeLayer(); return true; }
    return false;
  }
  if (ui.layer !== "settings") return false;
  if (b === "start") { closeLayer(); return true; }
  if (b === "lb" || b === "rb") { stepSection(b === "rb" ? 1 : -1); return true; }
  // Right from the list always lands on the section's first item, not the nearest one.
  if (b === "right" && !inPane()) { focusPane(); return true; }
  const stepper = ui.focus && ui.focus.dataset.act === "set-step";
  if (stepper && (b === "left" || b === "right")) { changeSetting(ui.focus, b === "right" ? 1 : -1); return true; }
  if (b === "b" && inPane()) { steamFixCancel(); setFocus($(`.rail-item[data-section="${section}"]`)); return true; }
  return false;
}
function stepSection(step) {
  const ids = SECTIONS.filter((s) => s.id).map((s) => s.id);
  const next = ids[(ids.indexOf(section) + step + ids.length) % ids.length];
  setFocus($(`.rail-item[data-section="${next}"]`));
}
