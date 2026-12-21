//! Top-right pop-up toasts (low battery, mode changes, Big Picture notices).

use super::keyboard::no_activate;
use crate::input::PadInfo;
use crate::state;
use std::time::Duration;
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

static LAST_TOAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
static TOAST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A small pop-up in the top-right corner that never takes focus, shown even over games.
pub fn toast(title: &str, body: &str) {
    *LAST_TOAST.lock().unwrap() = Some(std::time::Instant::now());
    show_toast(title, body, 7000, false);
}

/// A smaller, shorter pop-up naming the control mode. Skipped while a
/// regular pop-up (low battery, Big Picture) is still on screen.
pub fn mode_toast(title: &str, body: &str) {
    if LAST_TOAST.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(7)) {
        return;
    }
    show_toast(title, body, 2500, true);
}

fn show_toast(title: &str, body: &str, ms: u64, small: bool) {
    let Some(app) = state::app().cloned() else { return };
    let q = format!("toast.html?t={}&b={}&th={}{}", enc(title), enc(body), enc(&state::config().theme), if small { "&s=1" } else { "" });
    let (tw, th) = if small { (460.0, 104.0) } else { (520.0, 132.0) };
    let a = app.clone();
    // Build off the main thread: creating a webview waits on the main thread,
    // so doing it there (or in a sync command) hangs the app.
    drop(app);
    std::thread::spawn(move || {
        // Each pop-up gets its own window name. Windows closes the old one a
        // moment later, and Tauri refuses a new window under a name still in
        // use, so reusing "toast" dropped any pop-up that came while one showed.
        for (label, old) in a.webview_windows() {
            if label.starts_with("toast") {
                let _ = old.close();
            }
        }
        let label = format!("toast-{}", TOAST_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let built = WebviewWindowBuilder::new(&a, label, WebviewUrl::App(q.into()))
            .title("Steamed Potato")
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .transparent(true)
            .shadow(false)
            .inner_size(tw, th)
            .visible(false)
            .build();
        if let Err(e) = &built {
            crate::log::line(&format!("toast: couldn't open: {e}"));
        }
        if let Ok(w) = built {
            if let Ok(Some(mon)) = w.primary_monitor() {
                let scale = mon.scale_factor();
                let size = mon.size().to_logical::<f64>(scale);
                let pos = mon.position().to_logical::<f64>(scale);
                // Sizes above are for a 1080p screen at 100%: grow or shrink with
                // the screen, so a 4K TV at 100% or 720p at 150% gets the same look.
                let k = (size.width / 1920.0).min(size.height / 1080.0).max(0.5);
                let (w2, h2, gap) = ((tw * k).round(), (th * k).round(), (40.0 * k).round());
                let _ = w.set_size(LogicalSize::new(w2, h2));
                let _ = w.set_position(LogicalPosition::new(pos.x + size.width - w2 - gap, pos.y + gap));
            }
            no_activate(&w);
            let _ = w.show();
            let w2 = w.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                let _ = w2.close();
            });
        }
    });
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn low_battery(p: &PadInfo) {
    // Steam warns about its own controller while Big Picture is open.
    if p.kind == "steam" && state::big_picture() {
        return;
    }
    toast("Controller battery low", &format!("Player {} · {} · {}%", p.player, p.name, p.battery));
}
