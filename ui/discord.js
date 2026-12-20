// Discord tab: places the Discord panel and switches the pointer on and off.
"use strict";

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
