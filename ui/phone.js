// Dock: the Phone card. A QR code that opens the phone remote (served by
// remote.rs), the address and a 4-digit code for typing it by hand.
"use strict";

async function openPhone() {
  openLayer("phone-pair");
  $("#phone-qr").replaceChildren();
  $("#phone-url").textContent = "Starting…";
  $("#phone-code").replaceChildren();
  $("#phone-err").hidden = true;
  $("#phone-warn").hidden = true;
  const r = (await invoke("phone_pairing", { open: true })) || { error: "The phone remote couldn't start." };
  if (ui.layer !== "phone-pair") return;
  if (r.error) {
    $("#phone-url").textContent = "";
    $("#phone-err").textContent = r.error;
    $("#phone-err").hidden = false;
    return;
  }
  // The QR code is an SVG drawn in Rust from our own address: no outside data.
  const box = el("div"); box.innerHTML = r.qr;
  $("#phone-qr").replaceChildren(...box.childNodes);
  $("#phone-url").textContent = r.address;
  showPhoneCode(r.code);
  $("#phone-x").hidden = !r.paired;
  $("#phone-warn").hidden = !r.publicNetwork;
}

function showPhoneCode(code) {
  $("#phone-code").replaceChildren(...String(code).split("").map((d) => el("b", {}, d)));
}

function closePhone() { closeLayer(); }

// While the card is open: B closes it, X forgets paired phones, the rest wait.
function phonePad(b) {
  if (ui.layer !== "phone-pair") return false;
  if (b === "b") return false;
  if (b === "x") {
    invoke("phone_forget").then((n) => {
      $("#phone-x").hidden = true;
      note(n ? `Removed ${n} paired phone${n === 1 ? "" : "s"}` : "No phones were paired");
    });
  }
  return true;
}

listen("phone-code", ({ code }) => { if (ui.layer === "phone-pair") showPhoneCode(code); });
// Pairing closed on the PC side (menu hidden or the 5-minute limit).
listen("phone-pairing-closed", () => { if (ui.layer === "phone-pair") closeLayer(); });
listen("phone-paired", ({ name }) => {
  if (ui.layer === "phone-pair") closeLayer();
  note(`Your ${name} is paired. Use it as a remote any time.`);
});
