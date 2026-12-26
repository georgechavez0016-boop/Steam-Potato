// Steamed Potato menu: buttons and actions. Loaded last; the other scripts define the parts.
"use strict";

// ---------- Actions ----------
// What A does on each kind of widget, by its data-act. Each gets the widget
// and its data-index as a number.
const ACTIONS = {
  "pin": (n, i) => invoke("launch_pin", { index: i }),
  "pin-add": () => openPicker(),
  "pick": (n) => pickApp(n),
  "service": (n, i) => invoke("open_service", { index: i }),
  "np-resume": () => invoke("hide_menu", { resume: true }),
  "np-close": async () => { await invoke("now_playing_close", { force: false }); note("Asked it to close"); },
  "np-force": () => note(`Hold ${btnName("y")} to force close`),
  "media-prev": () => mediaControl("prev"),
  "media-toggle": () => mediaControl("toggle"),
  "media-next": () => mediaControl("next"),
  "media-open": async () => { if (!(await invoke("media_open"))) note(`Couldn't find ${ui.media ? ui.media.app : "its"} window`); },
  "win": (n) => invoke("focus_window", { hwnd: Number(n.dataset.hwnd) }),
  "mouse": () => invoke("mouse_mode"),
  "keyboard": () => invoke("open_keyboard"),
  "volume": async (n) => { await refreshVolume(); openLayer("pop-volume", n); },
  "output": async (n) => { await refreshOutputs(); openLayer("pop-output", n); },
  "power": (n) => openLayer("pop-power", n),
  "display": async (n) => { await refreshDisplays(); openLayer("pop-display", n); },
  "disp-main": (n) => changeDisplay("primary", n.dataset.id, n.dataset.name),
  "disp-only": (n) => changeDisplay("only", n.dataset.id, n.dataset.name),
  "disp-mode": (n) => changeDisplay(n.dataset.mode, "", ""),
  "disp-hdr": (n) => toggleHdr(n),
  "disp-keep": () => keepDisplay(),
  "disp-revert": () => revertDisplay(),
  "pair": () => openPairing(),
  "phone": () => openPhone(),
  "mute": () => toggleMute(),
  "set-output": (n) => setOutput(n),
  "sleep": () => { closeLayer(); invoke("power_action", { action: "sleep" }); },
  "bt-pair": (n) => pairDevice(n),
  "wake-check": () => wakeCheck(),
  "dc-point": () => setPointer(true),
  "dc-mute": () => invoke("discord_key", { what: "mute" }),
  "dc-deafen": () => invoke("discord_key", { what: "deafen" }),
  "dc-switcher": () => invoke("discord_key", { what: "switcher" }),
  "dc-type": () => invoke("discord_type"),
};

async function activate(n) {
  if (!n) return;
  if (n.dataset.holdA) { note(`Hold ${btnName("a")} to confirm`); return; }
  const run = ACTIONS[n.dataset.act];
  if (run) await run(n, Number(n.dataset.index));
  if (n.dataset.cast) invoke("open_cast", { kind: n.dataset.cast });
}

function back() {
  if (ui.layer === "ambient") return stopAmbient();
  if (ui.layer === "disp-confirm") return revertDisplay();
  if (ui.layer === "update-prompt") return updateLater();
  if (ui.layer === "phone-pair") return closePhone();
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
    // On a Home tile, Y switches Mouse mode instead (a tap, see onPadUp).
    const onTile = ui.focus && ui.focus.dataset.act === "pin";
    if (ui.tab === "home" && !ui.layer && ui.nowPlaying && !onTile) return $('[data-act="np-force"]');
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
  // A tap of Y on a Home tile switches whether it opens in Mouse mode.
  if (b === "y" && ms < 600 && ui.tab === "home" && !ui.layer && ui.focus && ui.focus.dataset.act === "pin") toggleTileMouse(ui.focus);
  if (b === "a" || b === "y") ui.holdFired = false;
}

// ---------- Controller input ----------
function onPad({ b }) {
  ui.idleSince = Date.now();
  document.body.classList.remove("calm");
  // A press while the startup logo is still up skips it; the press itself still counts.
  const splash = $("#splash.play");
  if (splash) splash.classList.add("skip");
  // While the on-screen keyboard is open, the controller belongs to it.
  if (ui.mode === "keyboard") return;
  if (ui.layer === "ambient") { stopAmbient(); return; }
  if (ui.mode === "pointer") { onPointerPad(b); return; }
  if (updatePad(b)) return;
  if (phonePad(b)) return;
  if (setupPad(b)) return;
  if (settingsPad(b)) return;
  const run = PAD[b];
  if (run) run(b);
}

// In pointer mode only a few buttons reach the page; the rest drive the cursor.
function onPointerPad(b) {
  if (b === "b") setPointer(false);
  else if (b === "y") invoke("open_keyboard");
  else if (b === "lb") { setPointer(false); cycleTab(-1); }
  else if (b === "rb") { setPointer(false); cycleTab(1); }
  else if (b === "start") { setPointer(false); openOptions(); }
}

// Left and right on the volume row change the volume; otherwise directions move focus.
function onDirection(b) {
  if (ui.focus && ui.focus.id === "vol-row" && (b === "left" || b === "right")) nudgeVolume(b === "right" ? 5 : -5);
  else move(b);
}

// Bumpers switch tabs, also from inside a dock popover, but not from a full-screen sheet.
const canSwitchTab = () => !ui.layer || ui.layer.startsWith("pop-");

// What each button does in the menu.
const PAD = {
  up: onDirection, down: onDirection, left: onDirection, right: onDirection,
  a: () => activate(ui.focus).catch((e) => console.error("activate", e)),
  b: () => back(),
  x: () => { minimizeFocused(); unpinFocused(); },
  lb: () => { if (canSwitchTab()) cycleTab(-1); },
  rb: () => { if (canSwitchTab()) cycleTab(1); },
  // A tap of Start (it acts on release, so Steam's long-press never starts).
  start: () => { if (canSwitchTab()) openOptions(); },
  // Music shortcuts, only while the menu is open and no layer is up (#42).
  lt: () => { if (!ui.layer) mediaControl("prev"); },
  rt: () => { if (!ui.layer) mediaControl("next"); },
  rs: () => { if (!ui.layer) mediaControl("toggle"); },
};

let tickTimer = 0;
const isAsleep = (m = ui.mode) => m === "hidden" || m === "mouse" || m === "media";
function syncTick() {
  clearInterval(tickTimer);
  tickTimer = 0;
  if (!isAsleep()) { tick(); tickTimer = setInterval(tick, 10000); }
}

// ---------- Events from Rust ----------
listen("pad", onPad);
listen("pad-kind", ({ kind }) => setPadKind(kind));
listen("pad-hold", onHold);
listen("pad-up", onPadUp);
listen("controllers", (list) => { ui.controllers = list || []; if (!isAsleep()) renderControllers(); });
listen("now-playing", (np) => { ui.nowPlaying = np; if (!isAsleep()) renderLive(); });
listen("mode", ({ mode }) => {
  const wasAsleep = isAsleep();
  ui.mode = mode;
  const asleep = isAsleep();
  // Show the cursor whenever the stick drives it (Discord pointer or mouse mode).
  document.body.classList.toggle("pointer", mode === "pointer" || mode === "mouse");
  document.body.classList.toggle("asleep", asleep);
  if (asleep) Motion.menuOut();
  else if (mode === "menu") Motion.menuIn();
  if (wasAsleep && !asleep) { renderControllers(); renderLive(); }
  syncTick();
  syncMediaTimer();
});
listen("media", (m) => {
  if (isAsleep()) ui.media = m && m.title ? m : null;
  else setMedia(m);
});
listen("goto", ({ tab }) => showTab(tab));
listen("bt-devices", (list) => { btFound = list || []; renderBt(); });
listen("shown", () => {
  Motion.menuIn();
  ui.idleSince = Date.now();
  if (ui.layer === "ambient") stopAmbient();
  refreshVolume(); refreshOutputs(); refreshDisplays(); refreshNetwork(); loadPins(); refreshMedia();
  if (ui.tab === "windows") refreshWindows();
  if (ui.tab === "discord") placeDiscord();
  ensureFocus();
});

// Mouse and touch still work, for anyone who reaches for them.
document.addEventListener("click", (e) => {
  const n = e.target.closest(".f");
  if (n) { setFocus(n); activate(n).catch((e) => console.error("activate", e)); }
  const p = e.target.closest(".place");
  if (p) showTab(p.dataset.tab);
});

// ---------- Start ----------
(async function start() {
  fit();
  const s = (await invoke("get_state")) || {};
  ui.mode = s.mode || "menu";
  document.body.classList.toggle("pointer", ui.mode === "pointer" || ui.mode === "mouse");
  document.body.classList.toggle("asleep", isAsleep());
  ui.controllers = s.controllers || [];
  if (ui.controllers[0]) padKind = ui.controllers[0].kind; // until a button is pressed
  applyGlyphs();
  ui.nowPlaying = s.nowPlaying || null;
  ui.ambientMinutes = s.ambientMinutes ?? 10;
  applyTheme(s.theme);
  $("#cast-title").textContent = `Cast to ${s.pcName || "this PC"}`;
  renderControllers(); renderLive();
  await loadPins();
  refreshMedia();
  refreshVolume(); refreshOutputs(); refreshNetwork();
  syncTick();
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
