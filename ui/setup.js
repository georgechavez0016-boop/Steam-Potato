// First-run setup: five full-screen steps, shown once, reopened from Help.
// Welcome, the buttons, two Steam fixes, Mouse mode and keyboard, Home tiles.
"use strict";

const SETUP_STEPS = ["welcome", "buttons", "steam", "mouse", "home"];
const SETUP_TITLES = { welcome: "Welcome", buttons: "Buttons", steam: "Steam", mouse: "Mouse and keyboard", home: "Home" };
let setupStep = 0;
let setupTried = false;     // held the menu combo during the Buttons step
let setupSuggest = [];      // apps offered on the Home step: { id, name, pinned }

// Apps worth offering on the Home step when they're installed, best first.
const SETUP_LIKELY = ["Spotify", "Xbox", "Netflix", "Plex", "Kodi", "VLC media player", "Playnite", "Moonlight",
  "Epic Games Launcher", "GOG GALAXY", "EA", "Ubisoft Connect", "Battle.net", "Prime Video", "Disney+",
  "Google Chrome", "Firefox", "Parsec"];

// Our own drawing of a generic controller (a static string). Face buttons are
// laid over it as HTML, so they take the glyphs of the controller in use.
const SETUP_PAD = '<svg viewBox="0 -96 640 536" class="sp-pad" aria-hidden="true">' +
  '<path d="M150 60C210 40 260 70 320 70S430 40 490 60C550 80 590 170 615 290C630 370 590 420 535 400C495 385 460 330 425 310H215C180 330 145 385 105 400C50 420 10 370 25 290C50 170 90 80 150 60Z" fill="#161C25" stroke="#647083" stroke-width="6" stroke-linejoin="round"/>' +
  '<circle class="k-ls" cx="190" cy="165" r="38"/><circle class="k-rs" cx="400" cy="250" r="38"/>' +
  '<path d="M220 214h24v24h24v24h-24v24h-24v-24h-24v-24h24z" fill="#1F2733" stroke="#647083" stroke-width="4" stroke-linejoin="round"/>' +
  '<rect class="k-back" x="262" y="148" width="40" height="26" rx="13"/><rect class="k-start" x="338" y="148" width="40" height="26" rx="13"/>' +
  '<rect class="k-lb" x="120" y="22" width="110" height="26" rx="13"/><rect class="k-rb" x="410" y="22" width="110" height="26" rx="13"/>' +
  '<g class="k-stem k-back"><line x1="282" y1="140" x2="282" y2="-14"/><circle cx="282" cy="140" r="4"/></g>' +
  '<g class="k-stem k-start"><line x1="358" y1="140" x2="358" y2="-14"/><circle cx="358" cy="140" r="4"/></g>' +
  '</svg>';
// What the Back and Start buttons are called on each controller.
const SETUP_KEY_NAMES = {
  xbox: { back: "View", start: "Menu" }, playstation: { back: "Create", start: "Options" },
  switch: { back: "−", start: "+" }, steam: { back: "View", start: "Menu" },
};
const COMBO_KEY = { back: "Back", start: "Start", lb: "LB", rb: "RB", ls: "Left stick", rs: "Right stick", guide: "Guide" };

// The drawing is 560 x 469 px (viewBox 0 -96 640 536), centred in the 820 x 640 px box.
const padAt = (x, y) => `left:${130 + x * 0.875}px;top:${169.5 + y * 0.875}px`;
function setupArt(hot) {
  const art = el("div", { class: "sp-art" });
  art.innerHTML = SETUP_PAD;
  for (const k of hot) for (const n of $$(".k-" + k, art)) n.classList.add("hot");
  // Face buttons: [button, x, y] in the drawing's 640 x 440 pad units.
  for (const [b, x, y] of [["a", 470, 200], ["b", 510, 160], ["x", 430, 160], ["y", 470, 120]]) {
    art.append(el("b", { class: "sp-face", "data-btn": b, style: padAt(x, y) }, b.toUpperCase()));
  }
  // Pill badges above the vertical stems for highlighted Back and Start.
  const names = SETUP_KEY_NAMES[padKind] || {};
  for (const [k, x, side] of [["back", 306, "l"], ["start", 334, "r"]]) {
    if (!hot.includes(k)) continue;
    const other = names[k] && names[k] !== COMBO_KEY[k] ? names[k] : null;
    art.append(el("span", { class: "sp-label " + side, style: padAt(x, -14) }, COMBO_KEY[k], other ? el("small", {}, other) : null));
  }
  return art;
}
function key(label, hot) { return el("span", { class: "sp-key" + (hot ? " hot" : "") }, label); }
function comboKeys(hot) {
  const list = (settings && settings.combo) || ["back", "start"];
  const out = [];
  list.forEach((k, i) => { if (i) out.push(" + "); out.push(key(COMBO_KEY[k] || k, hot)); });
  return out;
}
function spRow(lead, title, sub) {
  return el("div", { class: "sp-row" }, el("span", { class: "lead" }, ...lead), el("div", {}, title, sub ? el("small", {}, sub) : null));
}
function spPill(label, act, primary) {
  return el("button", { class: "pill f" + (primary ? " primary" : ""), "data-act": act }, label);
}

const SETUP_BODY = {
  welcome: () => {
    const pads = ui.controllers.length
      ? el("div", { class: "sp-pads" }, ...ui.controllers.map(capsule))
      : el("div", { class: "sp-pads" }, el("span", { class: "capsule empty" }, "No controller yet · plug one in"));
    const art = el("div", { class: "sp-art sp-hello" });
    art.append(el("img", { class: "sp-logo", src: "logo.svg", alt: "" }), pads);
    return [art, el("div", { class: "sp-text" },
      el("div", { class: "sp-eyebrow" }, "Hi there"),
      el("h1", {}, "Let's set up your couch PC"),
      el("p", {}, "Steamed Potato lets you run this PC from the sofa with just a controller. Five quick steps, about a minute."),
      el("div", { class: "sp-acts" }, spPill("Let's go", "setup-next", true)))];
  },
  buttons: () => {
    const combo = (settings && settings.combo) || ["back", "start"];
    const tryit = el("div", { class: "sp-try" + (setupTried ? " done" : ""), id: "sp-try" }, el("span", { class: "dot" }),
      setupTried ? "Nice, that's the one. It works over games too." : `Try it: hold ${comboLabel()} now. The menu hides; hold again to bring it back.`);
    return [setupArt(combo), el("div", { class: "sp-text" },
      el("div", { class: "sp-eyebrow" }, "Two buttons to remember"),
      el("h1", {}, `Hold ${comboLabel()}, from anywhere`),
      el("div", { class: "sp-rows" },
        spRow(comboKeys(true), "Hold: open or hide this menu", "Works over games and other apps"),
        spRow([key("Start")], "Tap: options for what you're on", "Plus Settings and Help"),
        spRow([el("b", { class: "sp-key", "data-btn": "a" }, "A"), el("b", { class: "sp-key", "data-btn": "b" }, "B")], "Open and go back"),
        spRow([el("b", { class: "sp-key", "data-btn": "lb" }, "LB"), el("b", { class: "sp-key", "data-btn": "rb" }, "RB")], "Switch between Home, Windows, Discord and Watch")),
      tryit,
      el("div", { class: "sp-acts" }, spPill("Next", "setup-next", true)))];
  },
  steam: () => {
    const shot = el("div", { class: "sp-art" }, el("div", { class: "sp-steam" },
      el("div", { class: "ttl" }, "Steam > Settings > Controller > Desktop Layout"),
      ...[["Right Joystick", "None", true], ["Left Joystick", "Keep"], ["Start: long press", "Remove", true], ["Trackpads", "Keep"]]
        .map(([a, b, hot]) => el("div", { class: "ln" + (hot ? " hot" : "") }, el("span", {}, a), el("span", {}, b)))));
    return [shot, el("div", { class: "sp-text" },
      el("div", { class: "sp-eyebrow" }, "Only if you use Steam"),
      el("h1", {}, "Two small Steam fixes"),
      el("p", {}, "With Steam running, its Desktop Layout fights with Mouse mode. Change two things, once, in Steam > Settings > Controller > Desktop Layout > Edit:"),
      el("ol", {},
        el("li", {}, "Set ", el("b", {}, "Right Joystick"), " to ", el("b", {}, "None"), ", so the right stick doesn't drag the mouse. The trackpads keep working."),
        el("li", {}, "Remove the ", el("b", {}, "Start long-press"), ", so holding the menu combo doesn't pop up \"Action Set Activated\".")),
      el("p", {}, "Or let Steamed Potato do both: Help > Steam setup > Fix Steam's Desktop Layout for me (Steam restarts)."),
      el("div", { class: "sp-acts" }, spPill("Done, next", "setup-next", true), spPill("I'll do it later", "setup-steam-later"), spPill("I don't use Steam", "setup-next")))];
  },
  mouse: () => {
    const art = el("div", { class: "sp-art sp-dock" });
    for (const [ic, label] of [["mouse", "Mouse"], ["keyboard", "Keyboard"]]) {
      art.append(el("div", { class: "sp-circle" }, el("span", { class: "circle" }, icon(ic)), el("span", {}, label)));
    }
    return [art, el("div", { class: "sp-text" },
      el("div", { class: "sp-eyebrow" }, "When an app needs a mouse"),
      el("h1", {}, "Mouse mode and the keyboard"),
      el("div", { class: "sp-rows" },
        spRow([key("Mouse")], "The stick or trackpad moves the pointer", null),
        spRow([el("b", { class: "sp-key", "data-btn": "a" }, "A"), el("b", { class: "sp-key", "data-btn": "x" }, "X")], "Click and right-click"),
        spRow([el("b", { class: "sp-key", "data-btn": "y" }, "Y")], "Opens the on-screen keyboard"),
        spRow([el("b", { class: "sp-key", "data-btn": "b" }, "B")], "Back to the menu")),
      el("p", {}, "Both are in the row of circles at the bottom of Home. Some Home tiles open in Mouse mode by themselves."),
      el("div", { class: "sp-acts" }, spPill("Next", "setup-next", true)))];
  },
  home: () => {
    const art = el("div", { class: "sp-art sp-tiles" });
    const grid = el("div", { class: "sp-grid", id: "sp-grid" },
      ...(setupSuggest.length ? setupSuggest.map(suggestTile) : [el("div", { class: "empty-note" }, "Pin an app on Home adds more any time.")]));
    art.append(grid, el("div", { class: "sp-cap" }, ...(setupSuggest.length ? ["Found on this PC · ", el("b", { "data-btn": "a" }, "A"), " to add or remove"] : [])));
    const pinned = $$('#pins [data-act="pin"] .tile-name').map((n) => n.textContent);
    const sw = el("button", { class: "srow f", "data-act": "setup-autostart" },
      el("div", {}, "Start with Windows", el("small", {}, "Opens this menu when you sign in")),
      el("span", { class: "val" }, el("span", { class: "sw" + (settings && settings.start_with_windows ? " on" : "") })));
    return [art, el("div", { class: "sp-text" },
      el("div", { class: "sp-eyebrow" }, "Last step"),
      el("h1", {}, "Pick your Home tiles"),
      el("p", {}, pinned.length ? `Already on Home: ${pinned.join(", ")}. Add anything else here, and change them any time on Home.` : "Add anything you'd like on Home."),
      el("div", { class: "sp-rows" }, sw),
      el("div", { class: "sp-acts" }, spPill("Finish", "setup-finish", true)))];
  },
};

function suggestTile(a) {
  const n = el("button", { class: "sp-tile f" + (a.pinned ? " on" : ""), "data-act": "setup-pin", "data-id": a.id },
    el("span", { class: "face" }, el("span", { class: "letter" }, a.name.slice(0, 1).toUpperCase()), el("span", { class: "tick" })),
    el("span", { class: "name" }, a.name));
  return n;
}

async function loadSuggestions() {
  const apps = (await invoke("pickable_apps")) || [];
  const byName = (name) => apps.find((a) => !a.pinned && a.name.toLowerCase() === name.toLowerCase());
  setupSuggest = SETUP_LIKELY.map(byName).filter(Boolean).slice(0, 6).map((a) => ({ id: a.id, name: a.name, pinned: false }));
}
async function loadSuggestIcons() {
  const tiles = $$("#sp-grid .sp-tile");
  if (!tiles.length) return;
  const icons = (await invoke("pickable_icons", { ids: tiles.map((n) => n.dataset.id) })) || [];
  tiles.forEach((n, i) => {
    const ic = icons[i];
    if (!ic || !ic.png) return;
    const face = $(".face", n);
    $(".letter", face)?.replaceWith(el("img", { src: ic.png, alt: "" }));
    if (ic.tint) face.style.background = ic.tint;
  });
}

async function openSetup() {
  closeOptions();
  settings = (await invoke("get_settings")) || settings || {};
  setupStep = 0;
  setupTried = false;
  openLayer("setup");
  showSetupStep(0);
  loadSuggestions();
}

function showSetupStep(i) {
  setupStep = Math.max(0, Math.min(SETUP_STEPS.length - 1, i));
  const id = SETUP_STEPS[setupStep];
  const dots = $("#sp-dots");
  dots.replaceChildren(...SETUP_STEPS.map((s, j) => el("i", { class: j < setupStep ? "done" : j === setupStep ? "cur" : "" })),
    el("span", {}, `${setupStep + 1} of ${SETUP_STEPS.length} · ${SETUP_TITLES[id]}`));
  const body = $("#sp-body");
  body.replaceChildren(...SETUP_BODY[id]());
  applyGlyphs(body);
  if (id === "home") loadSuggestIcons();
  ui.focus = null;
  setFocus($(".sp-acts .primary", body) || $$(".f", body)[0]);
}

async function finishSetup(skipped) {
  const res = await invoke("set_setting", { key: "setup_done", value: true });
  if (res) settings = res;
  closeLayer();
  note(skipped ? "Skipped. Setup is in Start > Help > Welcome setup." : "All set. Setup is in Start > Help > Welcome setup if you need it again.");
}

Object.assign(ACTIONS, {
  "setup-next": () => showSetupStep(setupStep + 1),
  "setup-steam-later": () => { note("It's in Start > Help > Steam setup too"); showSetupStep(setupStep + 1); },
  "setup-finish": () => finishSetup(false),
  "setup-autostart": async (n) => {
    const res = await invoke("set_setting", { key: "start_with_windows", value: !settings.start_with_windows });
    if (!res) return;
    settings = res;
    $(".sw", n).classList.toggle("on", !!settings.start_with_windows);
  },
  "setup-pin": async (n) => {
    const a = setupSuggest.find((s) => s.id === n.dataset.id);
    if (!a) return;
    if (!a.pinned) {
      if (!(await invoke("pin_app", { id: a.id }))) { note("Couldn't pin that one"); return; }
    } else {
      const tiles = (await invoke("pin_tiles")) || [];
      const index = tiles.findIndex((t) => t.name === a.name);
      if (index < 0 || (await invoke("unpin", { index })) == null) return;
    }
    a.pinned = !a.pinned;
    n.classList.toggle("on", a.pinned);
    await loadPins();
  },
  "help-setup": () => { closeLayer(); openSetup(); },
});

// Buttons while setup is open. Returns true when the press was used here.
function setupPad(b) {
  if (ui.layer !== "setup") return false;
  if (b === "b") { if (setupStep > 0) showSetupStep(setupStep - 1); return true; }
  if (b === "x") { finishSetup(true); return true; }
  // Start, the bumpers and Y do nothing here, so a stray press can't leave setup halfway.
  return ["start", "lb", "rb", "y"].includes(b);
}

// Holding the combo hides the menu and brings it back: that's the Buttons step's "try it".
listen("shown", () => {
  if (ui.layer !== "setup" || SETUP_STEPS[setupStep] !== "buttons" || setupTried) return;
  setupTried = true;
  const t = $("#sp-try");
  if (t) { t.classList.add("done"); t.lastChild.textContent = "Nice, that's the one. It works over games too."; }
});

// First run: open setup once the start-up logo has played.
(async function firstRun() {
  const s = await invoke("get_settings");
  if (!s || s.setup_done) return;
  setTimeout(() => { if (!ui.layer) openSetup(); }, 1600);
})();
