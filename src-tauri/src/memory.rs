//! Keeping memory down while the menu isn't in use.
//!
//! - Hidden menu: its WebView2 is made invisible and asked to use little
//!   memory. (Not suspended: calls waiting on a suspended page hang.)
//! - Discord panel: closed for good once it has been off screen for a while
//!   and no voice call is running. Opening the tab again reloads it (you stay
//!   signed in through its cookies).

use crate::state;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::Interface;

pub const DISCORD_LABEL: &str = "discord";
/// How long Discord may sit hidden before it's unloaded.
const DISCORD_GRACE: Duration = Duration::from_secs(90);

static DISCORD_HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// The menu was hidden: let its webview (and the keyboard's) use less memory.
pub fn menu_asleep(asleep: bool) {
    // The menu's own webview (not get_webview_window: that stops finding it
    // once the Discord panel shares the window).
    let Some(win) = state::app().and_then(|a| a.get_webview("main")) else { return };
    let _ = win.with_webview(move |pw| unsafe {
        let ctl = pw.controller();
        let Ok(core) = ctl.CoreWebView2() else { return };
        if asleep {
            let _ = ctl.SetIsVisible(false);
            if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                let _ = c19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }
            // The keyboard window sits hidden most of the time too.
            if let Some(osk) = state::app().and_then(|a| a.get_webview_window("osk")) {
                let _ = osk.with_webview(|pw| {
                    if let Ok(c19) = pw.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
                        let _ = c19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                    }
                });
            }
        } else {
            if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                let _ = c19.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
            let _ = ctl.SetIsVisible(true);
        }
    });
}

pub fn discord_hidden(hidden: bool) {
    *DISCORD_HIDDEN_AT.lock().unwrap() = hidden.then(Instant::now);
}

/// Called every second or so: unload Discord if it's been hidden a while
/// and isn't in a voice call.
pub fn check_discord() {
    let due = DISCORD_HIDDEN_AT.lock().unwrap().is_some_and(|t| t.elapsed() >= DISCORD_GRACE);
    if !due {
        return;
    }
    let Some(app) = state::app() else { return };
    let Some(wv) = app.get_webview(DISCORD_LABEL) else {
        discord_hidden(false);
        return;
    };
    if in_call(&wv) {
        return; // look again next time
    }
    discord_hidden(false);
    let _ = wv.close();
}

/// A voice call is likely running: Discord is playing sound, or WebView2
/// has the microphone open right now.
fn in_call(wv: &tauri::Webview) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = wv.with_webview(move |pw| unsafe {
        let mut playing = windows::core::BOOL(0);
        if let Ok(core) = pw.controller().CoreWebView2() {
            if let Ok(c8) = core.cast::<ICoreWebView2_8>() {
                let _ = c8.IsDocumentPlayingAudio(&mut playing);
            }
        }
        let _ = tx.send(playing.as_bool());
    });
    let playing = rx.recv_timeout(Duration::from_secs(2)).unwrap_or(true);
    playing || webview_mic_in_use()
}

/// Windows records which programs have the microphone open; WebView2's
/// entry has a start time and no stop time while it's in use.
fn webview_mic_in_use() -> bool {
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::System::Registry::*;
    unsafe {
        let base = HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged");
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &base, Some(0), KEY_READ, &mut key).is_err() {
            return false;
        }
        let mut found = false;
        let mut i = 0;
        loop {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            i += 1;
            let sub = String::from_utf16_lossy(&name[..len as usize]);
            if !sub.to_ascii_lowercase().ends_with("msedgewebview2.exe") {
                continue;
            }
            let read = |v: &str| -> u64 {
                let mut val = 0u64;
                let mut size = 8u32;
                let ok = RegGetValueW(key, &HSTRING::from(sub.as_str()), &HSTRING::from(v), RRF_RT_QWORD, None, Some(&mut val as *mut u64 as *mut _), Some(&mut size));
                if ok.is_ok() { val } else { 0 }
            };
            if read("LastUsedTimeStart") != 0 && read("LastUsedTimeStop") == 0 {
                found = true;
                break;
            }
        }
        let _ = RegCloseKey(key);
        let _ = PCWSTR::null();
        found
    }
}
