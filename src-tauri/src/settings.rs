//! The Settings and Help page: read and change settings from the controller,
//! and gather a diagnostics report for bug reports.

use crate::state;
use serde_json::{json, Value};

/// Buttons a menu combo may use. The face buttons and directions are left out
/// on purpose: they would also act in games every time the combo is pressed.
const COMBO_BUTTONS: &[&str] = &["back", "start", "lb", "rb", "ls", "rs", "guide"];

/// The settings the page shows, with their current values.
pub fn current() -> Value {
    let c = state::config();
    json!({
        "combo": c.combo,
        "combo_hold_ms": c.combo_hold_ms,
        "mouse_speed": c.mouse_speed,
        "haptics": c.haptics,
        "haptic_gain": c.haptic_gain,
        "low_battery_percent": c.low_battery_percent,
        "mode_toasts": c.mode_toasts,
        "ambient_minutes": c.ambient_minutes,
        "start_with_windows": c.start_with_windows,
        "setup_done": c.setup_done,
        "pc_name": c.pc_name,
        "update_check": c.update_check,
        "version": env!("CARGO_PKG_VERSION"),
        "config_path": crate::config::dir().join("config.json").to_string_lossy(),
        "config_error": crate::config::load_error(),
    })
}

/// Change one setting. Values outside the allowed range are refused, so a
/// stray press can't leave the menu unreachable. Returns the new settings.
pub fn set(key: &str, value: &Value) -> Result<Value, String> {
    let bad = || format!("Can't set {key} to {value}");
    match key {
        "combo" => {
            let list: Vec<String> = value
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let mut unique = list.clone();
            unique.sort();
            unique.dedup();
            // Two different buttons at least: "back, back" would be Back alone.
            let ok = unique.len() >= 2 && unique.len() == list.len() && list.iter().all(|b| COMBO_BUTTONS.contains(&b.as_str()));
            if !ok {
                return Err(bad());
            }
            state::update_config(|c| c.combo = list);
        }
        "combo_hold_ms" => {
            let v = value.as_u64().filter(|v| (300..=1500).contains(v)).ok_or_else(bad)?;
            state::update_config(|c| c.combo_hold_ms = v);
        }
        "mouse_speed" => {
            let v = value.as_f64().filter(|v| (6.0..=50.0).contains(v)).ok_or_else(bad)?;
            state::update_config(|c| c.mouse_speed = v as f32);
        }
        "haptics" => {
            let v = value.as_bool().ok_or_else(bad)?;
            state::update_config(|c| c.haptics = v);
        }
        "haptic_gain" => {
            let v = value.as_i64().filter(|v| (-20..=0).contains(v)).ok_or_else(bad)?;
            state::update_config(|c| c.haptic_gain = v as i8);
            // Let the user feel the new strength right away.
            crate::input::haptic(true);
        }
        "low_battery_percent" => {
            let v = value.as_i64().filter(|v| (0..=50).contains(v)).ok_or_else(bad)?;
            state::update_config(|c| c.low_battery_percent = v as i32);
        }
        "mode_toasts" => {
            let v = value.as_bool().ok_or_else(bad)?;
            state::update_config(|c| c.mode_toasts = v);
        }
        "ambient_minutes" => {
            let v = value.as_u64().filter(|v| *v <= 240).ok_or_else(bad)?;
            state::update_config(|c| c.ambient_minutes = v as u32);
        }
        "start_with_windows" => {
            let v = value.as_bool().ok_or_else(bad)?;
            state::update_config(|c| c.start_with_windows = v);
            apply_autostart(v);
        }
        "update_check" => {
            let v = value.as_bool().ok_or_else(bad)?;
            state::update_config(|c| c.update_check = v);
        }
        "setup_done" => {
            let v = value.as_bool().ok_or_else(bad)?;
            state::update_config(|c| c.setup_done = v);
        }
        _ => return Err(format!("Unknown setting {key}")),
    }
    crate::log::line(&format!("settings: {key} = {value}"));
    Ok(current())
}

/// Add or remove the sign-in Run entry.
pub fn apply_autostart(on: bool) {
    use tauri_plugin_autostart::ManagerExt;
    if let Some(app) = state::app() {
        let al = app.autolaunch();
        let _ = if on { al.enable() } else { al.disable() };
    }
}

/// A plain-text report to paste into a bug report: versions, controllers,
/// settings (pins and tiles by name only) and the end of the log.
pub fn diagnostics() -> String {
    let c = state::config();
    let mut out = String::new();
    out.push_str(&format!("Steamed Potato {} ({})\n", env!("CARGO_PKG_VERSION"), option_env!("SP_BUILD").unwrap_or("dev build")));
    out.push_str(&format!("Windows: {}\n", windows_version()));
    out.push_str(&format!("Mode: {:?}, Big Picture open: {}\n", state::mode(), state::big_picture()));
    out.push_str("Controllers:\n");
    let pads = state::controllers();
    if pads.is_empty() {
        out.push_str("  none\n");
    }
    for p in pads {
        out.push_str(&format!("  {} ({}), player {}, battery {}{}{}\n", p.name, p.kind, p.player, p.battery, if p.charging { ", charging" } else { "" }, if p.wired { ", wired" } else { "" }));
    }
    out.push_str(&format!(
        "Settings: combo {:?} hold {} ms, mouse speed {}, haptics {} ({} dB), low battery {}%, mode pop-ups {}, ambient {} min, start with Windows {}, update checks {}\n",
        c.combo, c.combo_hold_ms, c.mouse_speed, c.haptics, c.haptic_gain, c.low_battery_percent, c.mode_toasts, c.ambient_minutes, c.start_with_windows, c.update_check
    ));
    out.push_str(&format!("Pins: {}\n", c.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")));
    out.push_str(&format!("Watch: {}\n", c.services.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")));
    out.push_str("\nLast log lines (oldest first, newest at the bottom):\n");
    out.push_str(&log_tail(80));
    out
}

fn log_tail(n: usize) -> String {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return String::new() };
    let path = std::path::PathBuf::from(local).join("SteamedPotato").join("steamed-potato.log");
    // Lossy, so one odd byte (a window title in another code page) can't empty it.
    let text = String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

#[cfg(windows)]
fn windows_version() -> String {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let read = |name: windows::core::PCWSTR| -> String {
        let mut buf = [0u16; 128];
        let mut len = (buf.len() * 2) as u32;
        let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)) };
        if r.is_err() {
            return String::new();
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..n])
    };
    let build: u32 = read(w!("CurrentBuild")).parse().unwrap_or(0);
    // ProductName still says "Windows 10" on Windows 11.
    let product = read(w!("ProductName"));
    let product = if build >= 22000 { product.replace("Windows 10", "Windows 11") } else { product };
    format!("{} {} (build {})", product, read(w!("DisplayVersion")), build)
}

#[cfg(not(windows))]
fn windows_version() -> String {
    "not Windows".into()
}

/// The fix that got Discord voice past "DTLS Connecting" on George's PC.
#[cfg(windows)]
pub fn flush_dns() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn flush_dns() -> bool {
    false
}

/// Put text on the Windows clipboard. Done here, not in the page: the page
/// never has keyboard focus when the press came from a controller, and
/// WebView2 refuses clipboard writes without it.
#[cfg(windows)]
pub fn copy_text(text: &str) -> bool {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        // Another app may hold the clipboard for a moment.
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if !opened {
            return false;
        }
        let ok = (|| -> Option<()> {
            EmptyClipboard().ok()?;
            let mem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
            let ptr = GlobalLock(mem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(mem));
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(mem);
            // On success the clipboard owns the memory.
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_err() {
                let _ = GlobalFree(Some(mem));
                return None;
            }
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(not(windows))]
pub fn copy_text(_text: &str) -> bool {
    false
}
