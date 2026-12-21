// The Steam layout fix toggle on Help > Steam setup. Turning it on (or off)
// closes and restarts Steam, so the first A only arms it with a warning and a
// second A goes ahead. The Rust side checks that Steam came back and is on screen.
"use strict";

let steamFix = { status: null, armed: false, busy: false, result: "" };
let steamFixTimer = 0;

function steamFixRow() {
  const n = el("button", { class: "srow f steamfix", "data-act": "steam-fix" },
    el("div", {}, "Fix Steam's Desktop Layout for me", el("small", { class: "sf-sub" })),
    el("span", { class: "val" }));
  paintSteamFix(n);
  if (!steamFix.status) loadSteamFix();
  return n;
}

async function loadSteamFix() {
  steamFix.status = (await invoke("steam_fix_status")) || {};
  const n = $(".steamfix");
  if (n) paintSteamFix(n);
}

function steamFixText() {
  const st = steamFix.status;
  if (steamFix.busy) return "Restarting Steam. This can take a minute…";
  if (steamFix.armed) return `Steam will close and restart. Anything running in Steam closes too. Press ${btnName("a")} again to go ahead, ${btnName("b")} to cancel.`;
  if (steamFix.result) return steamFix.result;
  if (!st) return "Checking Steam…";
  if (!st.found) return "Steam isn't set up on this PC.";
  if (st.applied) return "On: right stick does nothing on the desktop, holding Start won't switch action sets. Steam restarts to undo.";
  return "Sets Right Joystick to None and removes the Start long-press, for every controller. Steam restarts. A backup is kept.";
}

function paintSteamFix(n) {
  const st = steamFix.status || {};
  const on = !!st.applied;
  $(".sf-sub", n).textContent = steamFixText();
  n.classList.toggle("armed", steamFix.armed);
  const val = $(".val", n);
  if (steamFix.busy) val.replaceChildren(el("span", { class: "spin" }));
  else val.replaceChildren(el("span", { class: "sw" + (on ? " on" : "") }));
}

function steamFixCancel() {
  if (!steamFix.armed) return;
  steamFix.armed = false;
  clearTimeout(steamFixTimer);
  const n = $(".steamfix");
  if (n) paintSteamFix(n);
}

ACTIONS["steam-fix"] = async (n) => {
  const st = steamFix.status;
  if (steamFix.busy || !st || !st.found) return;
  // Off with nothing to undo: there is no backup, so say how to change it in Steam.
  if (st.applied && !st.can_undo) {
    steamFix.result = "Set up in Steam itself, so there's no backup to undo. Change it in Steam > Settings > Controller.";
    return paintSteamFix(n);
  }
  if (!steamFix.armed) {
    steamFix.armed = true;
    steamFix.result = "";
    clearTimeout(steamFixTimer);
    steamFixTimer = setTimeout(steamFixCancel, 10000);
    return paintSteamFix(n);
  }
  clearTimeout(steamFixTimer);
  steamFix.armed = false;
  steamFix.busy = true;
  paintSteamFix(n);
  const out = (await invoke("steam_fix", { on: !st.applied })) || {};
  steamFix.busy = false;
  steamFix.result = out.message || "Something went wrong.";
  if (out.status) steamFix.status = out.status;
  // Steam's window took the front while it restarted; land back on this row
  // so the result is the first thing on screen.
  if (ui.layer !== "settings") await openSettings("steam");
  else if (section !== "steam") showSection("steam");
  const row = $(".steamfix");
  if (row) { paintSteamFix(row); setFocus(row); }
};
