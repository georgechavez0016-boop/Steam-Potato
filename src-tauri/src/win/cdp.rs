//! Real key presses inside a webview, through the DevTools protocol.
//! Page scripts can only make "untrusted" key events, which Discord ignores
//! for Enter (#56); Input.dispatchKeyEvent makes trusted ones and doesn't need
//! the webview to have the Windows keyboard focus.

use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::core::HSTRING;

/// Presses and releases Enter in the page's focused element. Call on the main thread.
pub fn press_enter(wv: &tauri::Webview) {
    let down = r#"{"type":"keyDown","key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13,"text":"\r","unmodifiedText":"\r"}"#;
    let up = r#"{"type":"keyUp","key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":13}"#;
    let _ = wv.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else {
            crate::log::line("discord: enter: no webview core");
            return;
        };
        for (step, params) in [("down", down), ("up", up)] {
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, _res| {
                if hr.is_err() {
                    crate::log::line(&format!("discord: enter key {step} failed: {hr:?}"));
                }
                Ok(())
            }));
            let r = core.CallDevToolsProtocolMethod(&HSTRING::from("Input.dispatchKeyEvent"), &HSTRING::from(params), &done);
            if let Err(e) = r {
                crate::log::line(&format!("discord: enter key {step} not sent: {e:?}"));
            }
        }
    });
}
