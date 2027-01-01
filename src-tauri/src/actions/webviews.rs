//! Embedded webviews: YouTube TV (full-screen window) and Discord (child webview inside the menu).

use super::keyboard::{open_keyboard, set_typing_to_discord};
use super::{main_hwnd, show_menu};
use crate::state::{self, Mode};
use crate::win::{inject, wins};
use std::time::Duration;
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

/// A smart-TV browser name, which makes youtube.com/tv serve its TV layout.
const TV_USER_AGENT: &str = "Mozilla/5.0 (SMART-TV; LINUX; Tizen 6.5) AppleWebKit/537.36 (KHTML, like Gecko) 85.0.4183.93/6.5 TV Safari/537.36";

static MEDIA_CREATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// YouTube's TV layout in Steamed Potato's own browser, with uBlock Origin
/// (George wants his ad blocker there, 20 Dec). Edge itself can't show the TV
/// layout: its built-in per-site compatibility list overrides --user-agent on
/// youtube.com, so YouTube sends the desktop site the d-pad can't drive.
/// The pad sends TV keys (Media mode).
pub fn open_youtube() {
    hide_discord();
    let Some(app) = state::app().cloned() else { return };
    let a = app.clone();
    // Build off the main thread: creating a webview waits on the main thread,
    // so doing it there (or in a sync command) hangs the app.
    drop(app);
    std::thread::spawn(move || {
        let _guard = MEDIA_CREATE.lock().unwrap();
        if let Some(w) = a.get_webview_window("media") {
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let local = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SteamedPotato");
        let extensions = crate::win::extensions::prepare(&local.join("extensions"));
        let url = "https://www.youtube.com/tv".parse().unwrap();
        let mut builder = WebviewWindowBuilder::new(&a, "media", WebviewUrl::External(url))
            .title("YouTube")
            .user_agent(TV_USER_AGENT)
            .fullscreen(true)
            .decorations(false)
            // Its own browser data: extension settings are per browser
            // environment, and the menu's must stay as they are.
            .data_directory(local.join("youtube-webview"))
            .background_color(tauri::window::Color(0, 0, 0, 255));
        if let Some(dir) = extensions {
            builder = builder.browser_extensions_enabled(true).extensions_path(dir);
        }
        match builder.build() {
            Ok(w) => {
                let _ = w.set_focus();
            }
            Err(e) => crate::log::line(&format!("youtube: view not made: {e}")),
        }
    });
    state::set_mode(Mode::Media);
}

/// Back on the pad in YouTube: close it and return to the menu.
pub fn close_media() {
    if let Some(w) = state::app().and_then(|a| a.get_webview_window("media")) {
        let w2 = w.clone();
        let _ = w.run_on_main_thread(move || {
            let _ = w2.close();
        });
    }
    show_menu();
}

// ---------- Discord (a child webview inside the menu) ----------

pub(super) const DISCORD_LABEL: &str = "discord";
static DISCORD_CREATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Show Discord's web app inside the given rectangle of the menu (logical px).
pub fn show_discord(x: f64, y: f64, w: f64, h: f64) {
    let Some(app) = state::app().cloned() else { return };
    let a = app.clone();
    // Build off the main thread: creating a webview waits on the main thread,
    // so doing it there (or in a sync command) hangs the app.
    drop(app);
    crate::memory::discord_hidden(false);
    std::thread::spawn(move || {
        let _guard = DISCORD_CREATE.lock().unwrap();
        let Some(win) = a.get_window("main") else { return };
        // The menu is drawn for 1080p and scaled to the screen; zoom Discord
        // the same way on bigger logical screens (a 4K TV at 100%) plus a 1.25x
        // 10-foot TV comfort boost so chat and channels read easily from the sofa.
        const DISCORD_TV_ZOOM: f64 = 1.25;
        let zoom = win
            .inner_size()
            .ok()
            .zip(win.scale_factor().ok())
            .map(|(s, f)| s.to_logical::<f64>(f))
            .map(|s| (s.width / 1920.0).min(s.height / 1080.0).max(1.0) * DISCORD_TV_ZOOM)
            .unwrap_or(DISCORD_TV_ZOOM);
        if let Some(wv) = a.get_webview(DISCORD_LABEL) {
            let _ = wv.set_position(LogicalPosition::new(x, y));
            let _ = wv.set_size(LogicalSize::new(w, h));
            let _ = wv.set_zoom(zoom);
            let _ = wv.show();
            return;
        }
        let url = "https://discord.com/app".parse().unwrap();
        // Discord keeps you signed in through its own cookies in our WebView2 profile.
        // Its own WebView2 environment (own browser and GPU processes), so
        // unloading Discord frees everything it used, not just its page.
        let mut builder = tauri::webview::WebviewBuilder::new(DISCORD_LABEL, WebviewUrl::External(url));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            builder = builder.data_directory(std::path::PathBuf::from(local).join("SteamedPotato").join("discord-webview"));
        }
        match win.add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h)) {
            Ok(wv) => {
                let _ = wv.set_zoom(zoom);
                allow_discord_media(&wv)
            }
            Err(e) => state::emit_main("note", serde_json::json!({ "text": format!("Discord didn't open: {e}") })),
        }
    });
}

/// Hide Discord but keep it running, so voice chat carries on.
pub fn hide_discord() {
    let Some(app) = state::app().cloned() else { return };
    if app.get_webview(DISCORD_LABEL).is_some() {
        crate::memory::discord_hidden(true);
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(wv) = a.get_webview(DISCORD_LABEL) {
            let _ = wv.hide();
        }
    });
}

/// "Type a message": put the keyboard focus in Discord's message box, then
/// open the on-screen keyboard, so the keys land in the channel you're in.
/// (Before, the focus stayed on our menu and the typing went nowhere.)
pub fn discord_type() {
    focus_discord_box("before keyboard");
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(120));
        open_keyboard();
        set_typing_to_discord(true);
        // Again once the keyboard is up, in case showing it moved the focus.
        std::thread::sleep(Duration::from_millis(250));
        focus_discord_box("after keyboard");
    });
}

/// Put the keyboard focus in Discord's message box.
fn focus_discord_box(when: &'static str) {
    let Some(app) = state::app().cloned() else { return };
    if let Some(h) = main_hwnd() {
        if !wins::is_front(h) {
            wins::focus(h);
        }
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(wv) = a.get_webview(DISCORD_LABEL) else {
            crate::log::line(&format!("discord_type {when}: no Discord panel"));
            return;
        };
        let focused = wv.set_focus().is_ok();
        // Discord's message box is a rich-text editor marked role=textbox. The log only
        // says the script ran: on Discord home (/channels/@me) there is no box to focus.
        let js = wv.eval(
            "(document.querySelector('[role=textbox][data-slate-editor]') || document.querySelector('[role=textbox]'))?.focus()",
        );
        let fg = wins::foreground().map(|w| w.title).unwrap_or_default();
        crate::log::line(&format!("discord_type {when}: panel focus={focused} box focus script ran={} foreground='{fg}'", js.is_ok()));
    });
}

/// Discord's own shortcuts: mute, deafen, quick switcher.
pub fn discord_key(what: &str) {
    let (mods, vk): (&[u16], u16) = match what {
        "mute" => (&[inject::VK_CONTROL, inject::VK_SHIFT], b'M' as u16),
        "deafen" => (&[inject::VK_CONTROL, inject::VK_SHIFT], b'D' as u16),
        "switcher" => (&[inject::VK_CONTROL], b'K' as u16),
        _ => return,
    };
    let Some(app) = state::app().cloned() else { return };
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(wv) = a.get_webview(DISCORD_LABEL) {
            let _ = wv.set_focus();
        }
    });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        inject::chord(mods, vk);
    });
}

/// Let Discord use the microphone and camera without asking every session.
/// Only pages on discord.com get this; any other site still asks as normal.
fn allow_discord_media(wv: &tauri::Webview) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::PermissionRequestedEventHandler;
    let _ = wv.with_webview(|pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let handler = PermissionRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = windows::core::PWSTR::null();
            args.Uri(&mut uri)?;
            let uri = webview2_com::take_pwstr(uri);
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            let media = kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE || kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA;
            if media && is_discord(&uri) {
                args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            }
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_PermissionRequested(&handler, &mut token);
    });
}

fn is_discord(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return false;
    }
    let host = authority.split(':').next().unwrap_or("").to_ascii_lowercase();
    host == "discord.com" || (host.ends_with(".discord.com") && !host.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_discord_validates_host_strictly() {
        assert!(is_discord("https://discord.com/app"));
        assert!(is_discord("https://DISCORD.COM/channels/@me"));
        assert!(is_discord("https://ptb.discord.com:443/app"));
        assert!(is_discord("https://canary.discord.com"));
        assert!(!is_discord("http://discord.com/app"));
        assert!(!is_discord("https://discord.com@evil.com/app"));
        assert!(!is_discord("https://evil@discord.com/app"));
        assert!(!is_discord("https://discord.com\\@evil.com/app"));
        assert!(!is_discord("https://notdiscord.com/app"));
        assert!(!is_discord("https://.discord.com/app"));
        assert!(!is_discord("https://"));
    }
}
