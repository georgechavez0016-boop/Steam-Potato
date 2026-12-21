// Dock: volume, sound output and Bluetooth pairing.
"use strict";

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
async function refreshVolume() { const v = await invoke("get_volume"); if (v) { ui.volume = v; renderVolume(); } }
function shortOutput(name) {
  const m = name.match(/\(([^()]+)\)\s*$/);
  return m ? m[1].replace(/^\d+-\s*/, "").trim() : name;
}
async function refreshOutputs() {
  ui.outputs = (await invoke("list_outputs")) || [];
  const cur = ui.outputs.find((o) => o.default);
  // The dock shows only the device part of Windows' name (George's pick, 20 Dec):
  // "SPDIF Interface (2- FiiO USB DAC-E10)" -> "FiiO USB DAC-E10". The list keeps full names.
  $("#out-label").textContent = cur ? shortOutput(cur.name) : "Sound output";
  $("#out-list").replaceChildren(...ui.outputs.map((o) =>
    el("button", { class: "menu-item f", "data-act": "set-output", "data-id": o.id },
      o.name, o.default ? el("span", { class: "check" }, "Playing now") : null)));
}

// ---------- Pairing ----------
let btFound = [];
function renderBt() {
  const box = $("#bt-found");
  box.replaceChildren(...(btFound.length ? btFound.map((d) =>
    el("button", { class: "dev-row f", "data-act": "bt-pair", "data-id": d.id },
      el("div", {}, d.name, el("small", {}, d.controller ? "Controller · ready to pair" : "Ready to pair")),
      el("span", { class: "state" }, el("b", { "data-btn": "a" }, "A"), " Pair"))) :
    [el("div", { class: "empty-note" }, "Nothing in pairing mode yet. Follow the steps on the right.")]));
  applyGlyphs(box);
  if (ui.layer === "pair") ensureFocus();
}

async function toggleMute() {
  const v = await invoke("set_mute", { muted: !(ui.volume && ui.volume.muted) });
  if (v) { ui.volume = v; renderVolume(); }
}
function nudgeVolume(step) {
  const lvl = Math.max(0, Math.min(100, ((ui.volume && ui.volume.level) || 0) + step));
  invoke("set_volume", { level: lvl }).then((v) => { if (v) { ui.volume = v; renderVolume(); } });
}
async function setOutput(n) {
  const ok = await invoke("set_output", { id: n.dataset.id });
  await refreshOutputs(); note(ok ? "Sound output changed" : "Couldn't switch output");
}
function openPairing() {
  btFound = []; renderBt(); openLayer("pair"); $("#bt-status").textContent = "Searching…";
  invoke("bt_scan", { on: true });
}
async function pairDevice(n) {
  $("#bt-status").textContent = "Pairing…";
  const res = await invoke("bt_pair", { id: n.dataset.id });
  $("#bt-status").textContent = res === "paired"
    ? "Paired. Searching for more…"
    : res ? `Didn't pair (${res}). Try again.` : "Didn't pair. Try again.";
}
// "Can my controller wake this PC?" on the pairing sheet.
async function wakeCheck() {
  $("#wake-out").textContent = "Checking…";
  const r = (await invoke("wake_report")) || { armed: [], programmable: [] };
  const usb = r.armed.filter((d) => /usb|hid|xbox|wireless|receiver/i.test(d));
  $("#wake-out").textContent = usb.length
    ? `Yes, these can wake this PC: ${usb.join(", ")}. Press the Home button on a controller using that receiver.`
    : r.programmable.some((d) => /usb|hid|receiver/i.test(d))
      ? "Not yet. A USB receiver here could wake the PC, but waking is switched off for it in Device Manager (Power Management tab). Built-in Bluetooth usually can't wake a sleeping PC."
      : "Probably not on this PC. Built-in Bluetooth usually can't wake a sleeping PC; a controller's USB receiver often can.";
}
