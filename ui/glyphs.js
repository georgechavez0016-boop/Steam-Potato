// Button labels that match the controller in use: Xbox letters, PlayStation
// shapes, Switch letters (its A and B sit on the other sides), Steam letters.
// Positions never change: the bottom button always selects.
"use strict";

// Our own shape drawings (static strings, never data from outside).
const SHAPES = {
  cross: '<svg class="shape" viewBox="0 0 16 16"><path d="M3 3l10 10M13 3L3 13" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/></svg>',
  circle: '<svg class="shape" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" stroke-width="2.2"/></svg>',
  square: '<svg class="shape" viewBox="0 0 16 16"><rect x="2.5" y="2.5" width="11" height="11" rx="1" fill="none" stroke="currentColor" stroke-width="2.2"/></svg>',
  triangle: '<svg class="shape" viewBox="0 0 16 16"><path d="M8 2.5 14 13H2z" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round"/></svg>',
};
// Per family: [label, colour] for each button. Colour null = plain text colour.
const GLYPHS = {
  xbox: { a: ["A", "#7BD36C"], b: ["B", "#F07067"], x: ["X", "#6AA8F0"], y: ["Y", "#F2C94C"], lb: ["LB"], rb: ["RB"], lt: ["LT"], rt: ["RT"], rs: ["RS"] },
  playstation: { a: [SHAPES.cross, "#8FB0F0"], b: [SHAPES.circle, "#F08A90"], x: [SHAPES.square, "#E29AD4"], y: [SHAPES.triangle, "#7FD8B4"], lb: ["L1"], rb: ["R1"], lt: ["L2"], rt: ["R2"], rs: ["R3"] },
  switch: { a: ["B"], b: ["A"], x: ["Y"], y: ["X"], lb: ["L"], rb: ["R"], lt: ["ZL"], rt: ["ZR"], rs: ["RS"] },
  steam: { a: ["A"], b: ["B"], x: ["X"], y: ["Y"], lb: ["L1"], rb: ["R1"], lt: ["L2"], rt: ["R2"], rs: ["R3"] },
};
GLYPHS.generic = GLYPHS.xbox;
let padKind = "xbox";

function applyGlyphs(root = document) {
  const set = GLYPHS[padKind] || GLYPHS.xbox;
  document.body.dataset.pad = padKind;
  for (const n of $$("[data-btn]", root)) {
    const [label, colour] = set[n.dataset.btn] || [n.dataset.btn.toUpperCase()];
    if (label.startsWith("<svg")) n.innerHTML = label; else n.textContent = label;
    n.style.color = colour || "";
  }
}
function setPadKind(kind) {
  if (!kind || kind === padKind) return;
  padKind = kind;
  applyGlyphs();
}
// The name a button goes by on this controller, for notes written as text.
function btnName(b) {
  const [label] = (GLYPHS[padKind] || GLYPHS.xbox)[b] || [b.toUpperCase()];
  if (!label.startsWith("<svg")) return label;
  return { a: "Cross", b: "Circle", x: "Square", y: "Triangle" }[b];
}
