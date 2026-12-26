//! Tauri commands for the dock, Discord, Watch/Cast, Settings/Help, Updates,
//! and Phone remote. Every command is async so webview creation off the main
//! thread can never deadlock the command queue.

use crate::win::{apps, audio, bt, power, steam, wake};
use crate::{actions, remote, settings, state, updates, win};
use serde_json::{json, Value};

// ---------- Dock ----------

#[tauri::command]
pub async fn mouse_mode() {
    actions::mouse_mode();
}

#[tauri::command]
pub async fn set_pointer(on: bool) {
    let m = state::mode();
    if on && m == state::Mode::Menu {
        win::inject::center_cursor();
        state::set_mode(state::Mode::Pointer);
    } else if !on && m == state::Mode::Pointer {
        state::set_mode(state::Mode::Menu);
    }
}

#[tauri::command]
pub async fn open_keyboard() {
    actions::open_keyboard();
}

#[tauri::command]
pub async fn close_keyboard() {
    actions::close_keyboard();
}

#[tauri::command]
pub async fn osk_type(text: String) {
    actions::osk_type(&text);
}

#[tauri::command]
pub async fn osk_key(name: String) {
    actions::osk_key(&name);
}

#[tauri::command]
pub async fn get_volume() -> Value {
    json!(audio::get_volume())
}

#[tauri::command]
pub async fn set_volume(level: u32) -> Value {
    json!(audio::set_volume(level))
}

#[tauri::command]
pub async fn set_mute(muted: bool) -> Value {
    json!(audio::set_mute(muted))
}

/// What's playing in other apps (issue #42); null when nothing is.
#[tauri::command]
pub async fn media_now() -> Value {
    json!(win::media::current().unwrap_or(None))
}

/// Play/pause/skip in the app that's playing: "toggle", "play", "pause", "next", "prev".
#[tauri::command]
pub async fn media_control(what: String) -> bool {
    win::media::control(&what).unwrap_or(false)
}

/// Bring the playing app's window to the front ("Open Spotify").
#[tauri::command]
pub async fn media_open() -> bool {
    let Some(h) = win::media::current().ok().flatten().and_then(|m| win::media::find_window(&m)) else { return false };
    actions::switch_to(h);
    true
}

#[tauri::command]
pub async fn list_outputs() -> Value {
    json!(audio::outputs())
}

#[tauri::command]
pub async fn set_output(id: String) -> bool {
    audio::set_output(&id)
}

#[tauri::command]
pub async fn power_action(action: String) -> bool {
    match action.as_str() {
        "sleep" => {
            actions::hide_menu(false);
            power::sleep()
        }
        "restart" => power::restart(),
        "shutdown" => power::shut_down(),
        _ => false,
    }
}

#[tauri::command]
pub async fn bt_scan(on: bool) -> Result<(), String> {
    if on {
        bt::start_scan().map_err(|e| e.message().to_string())
    } else {
        bt::stop_scan();
        Ok(())
    }
}

#[tauri::command]
pub async fn bt_pair(id: String) -> String {
    bt::pair(&id)
}

// ---------- Discord ----------

#[tauri::command]
pub async fn discord_show(x: f64, y: f64, w: f64, h: f64) {
    actions::show_discord(x, y, w, h);
}

#[tauri::command]
pub async fn discord_hide() {
    actions::hide_discord();
}

#[tauri::command]
pub async fn discord_key(what: String) {
    actions::discord_key(&what);
}

#[tauri::command]
pub async fn discord_type() {
    actions::discord_type();
}

// ---------- Watch ----------

#[tauri::command]
pub async fn service_tiles() -> Value {
    json!(apps::service_tiles(&state::config().services))
}

#[tauri::command]
pub async fn open_service(index: usize) -> bool {
    let cfg = state::config();
    let Some(s) = cfg.services.get(index) else { return false };
    if s.url == "youtube-tv" {
        actions::open_youtube();
        return true;
    }
    // Streaming sites need pointing and clicking, so the pad drives the
    // mouse straight away (George's pick); Back + Start or B brings the menu back.
    actions::hide_menu(false);
    let ok = apps::open_service(s);
    if ok {
        state::set_mode(state::Mode::Mouse);
    }
    ok
}

#[tauri::command]
pub async fn open_cast(kind: String) -> bool {
    match kind.as_str() {
        "youtube" => {
            actions::open_youtube();
            true
        }
        "spotify" => {
            actions::hide_menu(false);
            match apps::find_app("Spotify") {
                Some(id) => apps::shell_open(&format!("shell:AppsFolder\\{id}"), ""),
                None => apps::shell_open("spotify:", ""),
            }
        }
        "android" => {
            actions::hide_menu(false);
            match apps::find_app("Wireless Display") {
                Some(id) => apps::shell_open(&format!("shell:AppsFolder\\{id}"), ""),
                // Not installed yet: open the settings page that offers to add it.
                None => apps::shell_open("ms-settings:project", ""),
            }
        }
        _ => false,
    }
}

// ---------- Ambient and settings ----------

#[tauri::command]
pub async fn ambient_art() -> Value {
    json!(steam::hero_art(12))
}

// ---------- Settings and Help ----------

#[tauri::command]
pub async fn get_settings() -> Value {
    settings::current()
}

#[tauri::command]
pub async fn set_setting(key: String, value: Value) -> Result<Value, String> {
    settings::set(&key, &value)
}

#[tauri::command]
pub async fn diagnostics() -> String {
    settings::diagnostics()
}

/// Copy the diagnostics report to the clipboard. False if that failed.
#[tauri::command]
pub async fn copy_diagnostics() -> bool {
    settings::copy_text(&settings::diagnostics())
}

#[tauri::command]
pub async fn flush_dns() -> bool {
    settings::flush_dns()
}

#[tauri::command]
pub async fn network_status() -> win::net::NetStatus {
    tauri::async_runtime::spawn_blocking(win::net::status).await.unwrap_or_default()
}

#[tauri::command]
pub async fn steam_running() -> bool {
    tauri::async_runtime::spawn_blocking(win::steamfix::is_steam_running).await.unwrap_or(false)
}

#[tauri::command]
pub async fn close_steam() -> bool {
    tauri::async_runtime::spawn_blocking(win::steamfix::quit_steam).await.unwrap_or(false)
}

/// Is the Steam layout fix in, and can it be undone.
#[tauri::command]
pub async fn steam_fix_status() -> Value {
    json!(win::steamfix::status())
}

/// Apply (`on`) or undo the Steam layout fix. Closes and restarts Steam, so
/// this takes up to a couple of minutes; the menu comes back afterwards.
#[tauri::command]
pub async fn steam_fix(on: bool) -> Value {
    let out = tauri::async_runtime::spawn_blocking(move || win::steamfix::run(on)).await.unwrap_or_default();
    // The menu comes back to show the result on the switch's row. With Big
    // Picture open the menu stays out of its way, so say it in a pop-up.
    if out.restarted && !state::big_picture() {
        actions::show_menu();
    } else {
        actions::toast(if out.ok { "Steam layout fix" } else { "Steam layout fix didn't work" }, &out.message);
    }
    json!(out)
}

#[tauri::command]
pub async fn wake_report() -> Value {
    json!(wake::report())
}

// ---------- Updates ----------

#[tauri::command]
pub async fn update_status() -> Value {
    updates::pending()
}

#[tauri::command]
pub async fn check_updates() -> Result<Value, String> {
    updates::check(true).await
}

#[tauri::command]
pub async fn install_update() -> Result<(), String> {
    updates::install().await
}

#[tauri::command]
pub async fn skip_update() {
    updates::skip();
}

#[tauri::command]
pub async fn update_later() {
    updates::later();
}

// ---------- Phone remote ----------

/// The Phone card opened (QR code, address and code) or closed.
#[tauri::command]
pub async fn phone_pairing(open: bool) -> Value {
    if open {
        remote::open_pairing()
    } else {
        remote::close_pairing();
        Value::Null
    }
}

/// X on the Phone card: forget every paired phone. Returns how many.
#[tauri::command]
pub async fn phone_forget() -> usize {
    remote::forget_all()
}
