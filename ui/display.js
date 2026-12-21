// Dock: Display popover (main screen, Win+P modes, HDR) with keep-or-revert.
"use strict";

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
onLayerClose("disp-confirm", () => dispCountdown(false));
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

async function toggleHdr(n) {
  const ok = await invoke("set_hdr", { id: n.dataset.id, on: n.dataset.on !== "1" });
  await refreshDisplays(); ensureFocus(); note(ok ? "HDR changed" : "Couldn't change HDR");
}
async function keepDisplay() {
  dispCountdown(false); await invoke("keep_display"); closeLayer(); await refreshDisplays(); note("Display layout kept");
}
