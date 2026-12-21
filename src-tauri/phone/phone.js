// Steamed Potato phone remote. Served by the PC (src/remote.rs); talks to it
// over a WebSocket. Three tabs: Trackpad, Keyboard, Remote (George's pick).
"use strict";

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const TOKEN_KEY = "steamed-potato-token";
let token = localStorage.getItem(TOKEN_KEY) || "";
let ws = null;
let reconnectTimer = 0;
let failures = 0;
let pcName = "";

const buzz = (ms = 8) => { if (navigator.vibrate) navigator.vibrate(ms); };

// ---------- Pairing ----------
async function pair(body) {
  try {
    const r = await fetch("/pair", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    if (r.ok && j.token) {
      token = j.token;
      localStorage.setItem(TOKEN_KEY, token);
      pcName = j.pc || "";
      return "ok";
    }
    return j.error || "wrong";
  } catch {
    return "offline";
  }
}

function showPair(msg, isErr) {
  $("#pair").hidden = false;
  $("#tabs").hidden = true;
  $$(".view").forEach((v) => { if (v.id !== "pair") v.hidden = true; });
  $("#pc").hidden = true;
  if (msg) { $("#pair-msg").textContent = msg; $("#pair-msg").classList.toggle("err", !!isErr); }
}

$("#pair-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const code = $("#code").value.trim();
  if (!/^\d{4}$/.test(code)) return showPair("The code is 4 numbers.", true);
  const res = await pair({ code });
  if (res === "ok") return start();
  $("#code").value = "";
  if (res === "closed") showPair("Open the Phone circle on the TV first, then type the code it shows.", true);
  else if (res === "offline") showPair("Can't reach the PC. Is this phone on the same Wi-Fi?", true);
  else showPair("That code didn't match. Check the TV and try again.", true);
});

// ---------- Connection ----------
function setStatus(on, text) {
  const pc = $("#pc");
  pc.hidden = false;
  pc.classList.toggle("on", on);
  pc.textContent = text;
}

function connect() {
  clearTimeout(reconnectTimer);
  reconnectTimer = 0;
  if (ws && (ws.readyState === 0 || ws.readyState === 1)) return;
  const sock = new WebSocket(`ws://${location.host}/ws?t=${encodeURIComponent(token)}`);
  ws = sock;
  let opened = false;
  sock.onopen = () => { opened = true; failures = 0; setStatus(true, pcName || "Connected"); };
  sock.onmessage = (e) => {
    let m; try { m = JSON.parse(e.data); } catch { return; }
    if (m.t === "hello") { pcName = m.pc || pcName; setStatus(true, pcName || "Connected"); showVolume(m.vol); }
    if (m.t === "vol") showVolume(m.vol);
  };
  sock.onclose = async () => {
    if (ws !== sock) return;
    ws = null;
    setStatus(false, "Reconnecting…");
    if (!opened) failures++;
    // Still paired? If the PC says no, pair again.
    if (failures >= 2) {
      try {
        const r = await fetch(`/check?t=${encodeURIComponent(token)}`);
        if (r.status === 403) { localStorage.removeItem(TOKEN_KEY); token = ""; return showPair("This phone was removed on the TV. Pair it again."); }
      } catch { setStatus(false, "Can't reach the PC"); }
    }
    if (!token || ws) return;
    clearTimeout(reconnectTimer);
    reconnectTimer = setTimeout(connect, Math.min(8000, 600 * (failures + 1)));
  };
}

function send(msg) {
  if (ws && ws.readyState === 1) ws.send(JSON.stringify(msg));
}

// Phones drop the connection when the screen turns off; come back fast.
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && token && (!ws || ws.readyState > 1)) {
    failures = 0;
    clearTimeout(reconnectTimer);
    reconnectTimer = 0;
    if (!ws) connect();
  }
});
setInterval(() => send({ t: "getvol" }), 10000);

// ---------- Tabs ----------
function showTab(name) {
  $$(".tabs button").forEach((b) => b.classList.toggle("cur", b.dataset.tab === name));
  $$(".view").forEach((v) => { v.hidden = v.id !== "tab-" + name; });
  localStorage.setItem("steamed-potato-tab", name);
  if (name === "keys") setTimeout(() => $("#type").focus(), 50);
}
$$(".tabs button").forEach((b) => b.addEventListener("click", () => { buzz(); showTab(b.dataset.tab); }));

// ---------- Trackpad ----------
// One finger moves the cursor (faster swipes go further), a tap clicks.
// Two fingers scroll; a two-finger tap right-clicks.
const pad = $("#pad");
const touches = new Map();
let gesture = null;
let pending = { dx: 0, dy: 0, sx: 0, sy: 0 };
let frame = 0;

function flush() {
  frame = 0;
  const p = pending;
  if (p.dx || p.dy) send({ t: "move", dx: Math.round(p.dx), dy: Math.round(p.dy) });
  if (Math.abs(p.sy) >= 1 || Math.abs(p.sx) >= 1) send({ t: "scroll", dx: Math.round(p.sx), dy: Math.round(p.sy) });
  pending = { dx: p.dx - Math.round(p.dx), dy: p.dy - Math.round(p.dy), sx: p.sx - Math.round(p.sx), sy: p.sy - Math.round(p.sy) };
}
const queue = () => { if (!frame) frame = requestAnimationFrame(flush); };

pad.addEventListener("pointerdown", (e) => {
  pad.setPointerCapture(e.pointerId);
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
  if (touches.size === 1) gesture = { start: performance.now(), moved: 0, fingers: 1 };
  else if (gesture) gesture.fingers = Math.max(gesture.fingers, touches.size);
  pad.classList.add("touching");
});
pad.addEventListener("pointermove", (e) => {
  const t = touches.get(e.pointerId);
  if (!t) return;
  const dx = e.clientX - t.x, dy = e.clientY - t.y;
  t.x = e.clientX; t.y = e.clientY;
  if (gesture) gesture.moved += Math.abs(dx) + Math.abs(dy);
  if (touches.size === 1) {
    const speed = Math.hypot(dx, dy);
    const gain = 1.6 + Math.min(speed, 40) * 0.09;
    pending.dx += dx * gain; pending.dy += dy * gain;
  } else {
    // Two fingers: split the movement between them; moving up scrolls down, like a laptop.
    pending.sy += dy * 3 / touches.size; pending.sx -= dx * 3 / touches.size;
  }
  queue();
});
function lift(e) {
  if (!touches.delete(e.pointerId)) return;
  if (touches.size > 0) return;
  pad.classList.remove("touching");
  const g = gesture; gesture = null;
  if (!g) return;
  const quick = performance.now() - g.start < 260 && g.moved < 14;
  if (quick) { buzz(); send({ t: "click", b: g.fingers >= 2 ? "right" : "left" }); }
}
pad.addEventListener("pointerup", lift);
pad.addEventListener("pointercancel", lift);

// Left and Right click: held down for as long as the finger stays, so a
// second finger on the pad can drag.
$$("[data-mouse]").forEach((b) => {
  const which = b.dataset.mouse;
  b.addEventListener("pointerdown", (e) => { e.preventDefault(); b.setPointerCapture(e.pointerId); b.classList.add("held"); buzz(); send({ t: "button", b: which, down: true }); });
  const up = () => { if (!b.classList.contains("held")) return; b.classList.remove("held"); send({ t: "button", b: which, down: false }); };
  b.addEventListener("pointerup", up);
  b.addEventListener("pointercancel", up);
});

// ---------- Keyboard ----------
// What the box held last time: each change is sent as backspaces for what went
// away and the new letters, so autocorrect and suggestions work on the PC too.
const box = $("#type");
let sent = "";
box.addEventListener("input", () => {
  const now = Array.from(box.value), was = Array.from(sent);
  let same = 0;
  while (same < now.length && same < was.length && now[same] === was[same]) same++;
  for (let i = same; i < was.length; i++) send({ t: "key", k: "backspace" });
  const add = now.slice(same).join("");
  if (add) send({ t: "text", s: add });
  sent = box.value;
});
box.addEventListener("keydown", (e) => {
  // Backspace in an empty box still deletes on the PC.
  if (e.key === "Backspace" && box.value === "") send({ t: "key", k: "backspace" });
});
$("#type-form").addEventListener("submit", (e) => {
  e.preventDefault();
  send({ t: "key", k: "enter" });
  box.value = ""; sent = "";
  buzz();
});
$$("[data-key]").forEach((b) => b.addEventListener("click", (e) => {
  e.preventDefault();
  buzz();
  send({ t: "key", k: b.dataset.key });
  // The shortcut acted on the PC; start a fresh line in the box.
  box.value = ""; sent = "";
}));
// Keep the phone keyboard up while tapping shortcut keys.
$$("[data-key]").forEach((b) => b.addEventListener("pointerdown", (e) => e.preventDefault()));

// ---------- Remote ----------
// Directions repeat while held, like a controller.
$$("[data-pad]").forEach((b) => {
  let rep = null, delay = null;
  const press = () => { buzz(); send({ t: "pad", b: b.dataset.pad }); };
  const stop = () => { clearTimeout(delay); clearInterval(rep); delay = rep = null; };
  b.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    press();
    if (b.classList.contains("dir")) delay = setTimeout(() => { rep = setInterval(press, 130); }, 420);
  });
  b.addEventListener("pointerup", stop);
  b.addEventListener("pointerleave", stop);
  b.addEventListener("pointercancel", stop);
});
$$("[data-media]").forEach((b) => b.addEventListener("click", () => { buzz(); send({ t: "media", k: b.dataset.media }); }));
$("#mute").addEventListener("click", () => { buzz(); send({ t: "mute" }); });

const vol = $("#vol");
let volDragging = false, volTimer = 0;
function showVolume(v) {
  if (!v) return;
  $("#mute").classList.toggle("muted", !!v.muted);
  if (volDragging) return;
  vol.value = v.level;
  $("#vol-num").textContent = v.level;
}
vol.addEventListener("pointerdown", () => { volDragging = true; });
vol.addEventListener("pointerup", () => { volDragging = false; });
vol.addEventListener("pointercancel", () => { volDragging = false; });
vol.addEventListener("input", () => {
  $("#vol-num").textContent = vol.value;
  if (!volTimer) volTimer = setTimeout(() => { volTimer = 0; send({ t: "volume", v: Number(vol.value) }); }, 80);
});
vol.addEventListener("change", () => { volDragging = false; send({ t: "volume", v: Number(vol.value) }); });

// ---------- Start ----------
function start() {
  $("#pair").hidden = true;
  $("#tabs").hidden = false;
  showTab(localStorage.getItem("steamed-potato-tab") || "pad");
  setStatus(false, "Connecting…");
  connect();
}

(async function boot() {
  // Opened from the QR code: pair with its one-time secret, then drop it from the address.
  const m = location.hash.match(/p=([0-9a-f]+)/);
  if (m) {
    history.replaceState(null, "", "/");
    const res = await pair({ secret: m[1] });
    if (res === "ok") return start();
    if (!token) return showPair(res === "closed"
      ? "That QR code was already used or the card on the TV was closed. Open the Phone circle again and scan the new code."
      : "Couldn't pair from that QR code. Type the code from the TV instead.", true);
  }
  if (token) start(); else showPair();
})();
