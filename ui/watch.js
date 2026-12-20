// Watch tab: streaming tiles.
"use strict";

// ---------- Watch tab ----------
async function loadServices() {
  const tiles = (await invoke("service_tiles")) || [];
  $("#services").replaceChildren(...tiles.map((t, i) => tile(t, i, "service")));
  if (ui.tab === "watch") ensureFocus();
}
