// Auto updates: the prompt when GitHub has a newer version, and Check now in
// Settings > About. Rust does the checking, downloading and installing.
"use strict";

const upd = {
  info: null,      // { version, current, notes } of the update on offer
  busy: false,     // downloading or installing: the prompt can't be closed
  openedAt: 0,     // when the prompt last opened (Date.now())
};

// Offer it only while the menu is up and nothing else is open, so it never
// lands on top of a game or in the middle of something.
function offerUpdate() {
  if (!upd.info || upd.busy || ui.mode !== "menu" || ui.layer) return;
  openUpdatePrompt(upd.info);
}

function openUpdatePrompt(info) {
  upd.info = info;
  $("#upd-title").textContent = `Steamed Potato ${info.version} is ready`;
  $("#upd-body").textContent = `You have ${info.current}. Updating takes about a minute; the menu closes and comes back by itself.`;
  $("#upd-notes").textContent = info.notes || "";
  $("#upd-track").hidden = true;
  $("#upd-fill").style.width = "0%";
  $("#upd-row").hidden = false;
  $("#upd-hint").hidden = false;
  openLayer("update-prompt");
  // Start on Later, and ignore A for a moment: the prompt can slide in just
  // as you press A to open something, and that press mustn't start an update.
  setFocus($('[data-act="upd-later"]'));
  upd.openedAt = Date.now();
}

function updateLater() {
  if (upd.busy) return;
  upd.info = null;
  invoke("update_later");
  closeLayer();
  note("Asking again in a few hours. Settings > About has Check now.");
}

async function updateNow() {
  if (upd.busy) return;
  upd.busy = true;
  $("#upd-row").hidden = true;
  $("#upd-hint").hidden = true;
  $("#upd-track").hidden = false;
  $("#upd-body").textContent = "Downloading…";
  $("#upd-notes").textContent = "";
  setFocus(null);
  try {
    // On success the app closes here and the setup starts the new version,
    // so this only comes back when something went wrong.
    await T.core.invoke("install_update");
  } catch (e) {
    upd.busy = false;
    $("#upd-track").hidden = true;
    $("#upd-row").hidden = false;
    $("#upd-hint").hidden = false;
    $("#upd-body").textContent = `Couldn't update: ${String(e).slice(0, 120)}`;
    ensureFocus();
  }
}

// While the prompt is open: B is Later, and nothing else leaves it.
function updatePad(b) {
  if (ui.layer !== "update-prompt") return false;
  if (upd.busy) return true;
  if (["lb", "rb", "start"].includes(b)) return true;
  return false;
}

Object.assign(ACTIONS, {
  "upd-now": () => { if (Date.now() - (upd.openedAt || 0) >= 600) updateNow(); },
  "upd-later": () => updateLater(),
  "upd-skip": () => {
    const v = upd.info && upd.info.version;
    upd.info = null;
    invoke("skip_update");
    closeLayer();
    note(v ? `Skipped ${v}. A newer version will still be offered.` : "Skipped");
  },
  "upd-check": async () => {
    const out = $("#upd-out");
    if (out) out.textContent = "Checking…";
    try {
      const info = await T.core.invoke("check_updates");
      if (!info) { if (out && out.isConnected) out.textContent = "You have the newest version."; return; }
      if (out && out.isConnected) out.textContent = `${info.version} is available.`;
      if (ui.layer === "settings") closeLayer();
      openUpdatePrompt(info);
    } catch (e) {
      if (out && out.isConnected) out.textContent = String(e).slice(0, 120);
    }
  },
});

listen("update-available", (info) => { upd.info = info; offerUpdate(); });
listen("update-progress", ({ percent, installing }) => {
  $("#upd-fill").style.width = `${percent}%`;
  $("#upd-body").textContent = installing
    ? "Installing. Steamed Potato restarts by itself in a moment."
    : `Downloading… ${percent}%`;
});
// The menu just opened: a waiting update gets its turn (after the open animation).
listen("shown", () => setTimeout(offerUpdate, 700));
invoke("update_status").then((info) => { if (info) { upd.info = info; offerUpdate(); } });
