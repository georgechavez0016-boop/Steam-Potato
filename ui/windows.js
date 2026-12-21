// Windows tab: the list of open windows.
"use strict";

// ---------- Windows tab ----------
async function refreshWindows() {
  ui.windows = (await invoke("list_windows")) || [];
  const list = $("#win-list");
  const keep = ui.focus && list.contains(ui.focus) ? ui.focus.dataset.hwnd : null;
  const rows = ui.windows.map((w) => {
    const ic = el("span", { class: "icon" });
    ic.style.background = w.tint || "#1F2733";
    if (w.icon) ic.append(el("img", { src: w.icon, alt: "" }));
    const exe = (w.exe || "").split(/[\\/]/).pop().replace(/\.exe$/i, "");
    const row = el("button", { class: "win-row f", "data-act": "win", "data-hwnd": String(w.hwnd), "data-pid": String(w.pid), "data-exe": w.exe || "", "data-hold-y": "2000" },
      ic, el("div", {}, el("div", { class: "t" }, w.title), el("div", { class: "s" }, exe)));
    row.addEventListener("focusin-pad", () => { $("#win-name").textContent = w.title; });
    return row;
  });
  list.replaceChildren(el("h2", {}, "Open windows"), ...(rows.length ? rows : [el("div", { class: "empty-note" }, "No open windows.")]));
  if (ui.tab === "windows" && !ui.layer) {
    ui.focus = null;
    const again = keep && $(`[data-hwnd="${keep}"]`, list);
    if (again) setFocus(again); else ensureFocus();
  }
}

// X on the Windows tab minimizes the focused window.
function minimizeFocused() {
  if (ui.tab === "windows" && !ui.layer && ui.focus && ui.focus.dataset.hwnd) {
    invoke("minimize_window", { hwnd: Number(ui.focus.dataset.hwnd) });
    note("Minimized");
  }
}
