//! Real input inside a webview, through the DevTools protocol.
//! Page scripts can only make "untrusted" events. Discord's editor ignores
//! untrusted keys, and document.execCommand text skips the beforeinput event
//! its editor listens to, so its model stays empty while the box shows text
//! and Enter sends nothing (#56). DevTools input is trusted and doesn't need
//! the webview to have the Windows keyboard focus.

use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::core::HSTRING;

/// Types text into the page's focused element. Call on the main thread.
pub fn insert_text(wv: &tauri::Webview, text: &str) {
    let params = serde_json::json!({ "text": text }).to_string();
    call(wv, "Input.insertText", vec![params], "text");
}

/// Presses and releases a key in the page's focused element: "Enter" or "Backspace",
/// optionally with Shift held (Shift+Enter is a new line in chat boxes).
/// Call on the main thread.
pub fn press(wv: &tauri::Webview, key: &'static str, shift: bool) {
    let vk = if key == "Enter" { 13 } else { 8 };
    let mods = if shift { 8 } else { 0 };
    let mut down = serde_json::json!({ "type": "rawKeyDown", "key": key, "code": key,
        "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": mods });
    let up = serde_json::json!({ "type": "keyUp", "key": key, "code": key,
        "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": mods });
    let mut steps = vec![down.to_string()];
    if key == "Enter" {
        // Enter also types a character; Chrome's own Enter is rawKeyDown + char.
        down["type"] = "char".into();
        down["text"] = "\r".into();
        down["unmodifiedText"] = "\r".into();
        steps.push(down.to_string());
    }
    steps.push(up.to_string());
    call(wv, "Input.dispatchKeyEvent", steps, key);
}

/// Runs one DevTools method once per parameter set, in order, logging each result.
fn call(wv: &tauri::Webview, method: &'static str, steps: Vec<String>, tag: &'static str) {
    let r = wv.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else {
            crate::log::line(&format!("cdp {tag}: no webview core"));
            return;
        };
        for (i, params) in steps.into_iter().enumerate() {
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, res| {
                crate::log::line(&format!("cdp {tag} step {i}: {method} -> {hr:?} {res}"));
                Ok(())
            }));
            if let Err(e) = core.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &done) {
                crate::log::line(&format!("cdp {tag} step {i}: {method} not sent: {e:?}"));
            }
        }
    });
    if let Err(e) = r {
        crate::log::line(&format!("cdp {tag}: with_webview failed: {e}"));
    }
}
