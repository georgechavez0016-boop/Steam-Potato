// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod input;
mod log;
mod memory;
mod state;
mod win;

use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use win::{apps, audio, bt, power, steam, wake, wins};

// Every command is async: Tauri runs sync commands on the main thread, and a
// command that builds a webview there (Discord, YouTube, pop-ups) waits on
// that same thread forever, which jams every command after it.

// ---------- Home ----------

/// Everything Home needs on first paint.
#[tauri::command]
async fn get_state() -> Value {
    let cfg = state::config();
    json!({
        "controllers": state::controllers(),
        "nowPlaying": state::now_playing(),
        "mode": state::mode(),
        "bigPicture": state::big_picture(),
        "ambientMinutes": cfg.ambient_minutes,
        "pcName": cfg.pc_name,
        "combo": cfg.combo,
    })
}

#[tauri::command]
async fn pin_tiles() -> Value {
    json!(apps::pin_tiles(&state::config().pins))
}

#[tauri::command]
async fn launch_pin(index: usize) -> bool {
    let cfg = state::config();
    let Some(pin) = cfg.pins.get(index) else { return false };
    match pin.target.as_str() {
        "discord:" => {
            state::emit_main("goto", json!({ "tab": "discord" }));
            true
        }
        "steam://open/bigpicture" => {
            actions::open_big_picture();
            true
        }
        t => {
            actions::hide_menu(false);
            apps::shell_open(t, &pin.args)
        }
    }
}

#[tauri::command]
async fn hide_menu(resume: bool) {
    actions::hide_menu(resume);
}

#[tauri::command]
async fn now_playing_close(force: bool) -> bool {
    let Some(np) = state::now_playing() else { return false };
    let ok = if force {
        wins::kill_checked(np.pid, np.hwnd, &np.exe)
    } else {
        wins::close(wins::hwnd(np.hwnd));
        true
    };
    if force {
        state::set_now_playing(None);
    }
    ok
}

// ---------- Windows tab ----------

#[tauri::command]
async fn list_windows() -> Value {
    json!(wins::list())
}

#[tauri::command]
async fn focus_window(hwnd: isize) {
    actions::switch_to(hwnd);
}

#[tauri::command]
async fn list_displays() -> win::display::Layout {
    win::display::layout()
}

#[tauri::command]
async fn display_change(kind: String, id: String) -> bool {
    actions::display_change(&kind, &id)
}

#[tauri::command]
async fn keep_display() {
    actions::keep_display();
}

#[tauri::command]
async fn revert_display() {
    actions::revert_display();
}

#[tauri::command]
async fn set_hdr(id: String, on: bool) -> bool {
    win::display::set_hdr(&id, on)
}

#[tauri::command]
async fn close_window(hwnd: isize) {
    wins::close(wins::hwnd(hwnd));
}

#[tauri::command]
async fn minimize_window(hwnd: isize) {
    wins::minimize(wins::hwnd(hwnd));
}

#[tauri::command]
async fn kill_window(pid: u32, hwnd: isize, exe: String) -> bool {
    let ok = wins::kill_checked(pid, hwnd, &exe);
    if state::now_playing().map(|n| n.pid == pid).unwrap_or(false) {
        state::set_now_playing(None);
    }
    ok
}

// ---------- Dock ----------

#[tauri::command]
async fn mouse_mode() {
    actions::mouse_mode();
}

#[tauri::command]
async fn set_pointer(on: bool) {
    let m = state::mode();
    if on && m == state::Mode::Menu {
        win::inject::center_cursor();
        state::set_mode(state::Mode::Pointer);
    } else if !on && m == state::Mode::Pointer {
        state::set_mode(state::Mode::Menu);
    }
}

#[tauri::command]
async fn open_keyboard() {
    actions::open_keyboard();
}

#[tauri::command]
async fn close_keyboard() {
    actions::close_keyboard();
}

#[tauri::command]
async fn osk_type(text: String) {
    win::inject::type_text(&text);
}

#[tauri::command]
async fn osk_key(name: String) {
    actions::osk_key(&name);
}

#[tauri::command]
async fn get_volume() -> Value {
    json!(audio::get_volume())
}

#[tauri::command]
async fn set_volume(level: u32) -> Value {
    json!(audio::set_volume(level))
}

#[tauri::command]
async fn set_mute(muted: bool) -> Value {
    json!(audio::set_mute(muted))
}

#[tauri::command]
async fn list_outputs() -> Value {
    json!(audio::outputs())
}

#[tauri::command]
async fn set_output(id: String) -> bool {
    audio::set_output(&id)
}

#[tauri::command]
async fn power_action(action: String) -> bool {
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
async fn bt_scan(on: bool) -> Result<(), String> {
    if on {
        bt::start_scan().map_err(|e| e.message().to_string())
    } else {
        bt::stop_scan();
        Ok(())
    }
}

#[tauri::command]
async fn bt_pair(id: String) -> String {
    bt::pair(&id)
}

// ---------- Discord ----------

#[tauri::command]
async fn discord_show(x: f64, y: f64, w: f64, h: f64) {
    actions::show_discord(x, y, w, h);
}

#[tauri::command]
async fn discord_hide() {
    actions::hide_discord();
}

#[tauri::command]
async fn discord_key(what: String) {
    actions::discord_key(&what);
}

// ---------- Watch ----------

#[tauri::command]
async fn service_tiles() -> Value {
    json!(apps::service_tiles(&state::config().services))
}

#[tauri::command]
async fn open_service(index: usize) -> bool {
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
async fn open_cast(kind: String) -> bool {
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
async fn ambient_art() -> Value {
    json!(steam::hero_art(12))
}

#[tauri::command]
async fn wake_report() -> Value {
    json!(wake::report())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {
            // Starting it again just opens the menu.
            actions::show_menu();
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--startup"])))
        .setup(|app| {
            state::init(app.handle().clone());

            // Open at sign-in, as George asked. Users can turn it off in Windows' Startup apps.
            // Re-register every start so the entry points at this copy of the exe
            // (a newer preview unzipped elsewhere used to keep starting the old one).
            let auto = app.autolaunch();
            let _ = auto.enable();

            let open = MenuItem::with_id(app, "open", "Open menu", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Steam Potato", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("icon"))
                .tooltip("Steam Potato: hold Back + Start for the menu")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => actions::show_menu(),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            apps::warm_up();
            input::spawn();
            actions::watch_big_picture();

            // Starting with Windows: open into the menu unless Big Picture already has the screen.
            let startup = std::env::args().any(|a| a == "--startup");
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(if startup { 1500 } else { 200 }));
                if !state::big_picture() {
                    actions::show_menu();
                }
                if let Some(why) = config::load_error() {
                    actions::toast("Settings file has a mistake", &format!("Using default settings. {why}"));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the menu window hides it; the app keeps running in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    actions::hide_menu(true);
                }
            }
            // The menu came back by Alt+Tab, the taskbar or a click: the
            // controller should drive it, same as after Back + Start.
            if let tauri::WindowEvent::Focused(true) = event {
                if actions::just_hidden() {
                    return;
                }
                if window.label() == "main" {
                    memory::menu_asleep(false);
                }
                if window.label() == "main" && matches!(state::mode(), state::Mode::Hidden | state::Mode::Mouse) {
                    state::set_mode(state::Mode::Menu);
                    state::emit_main("shown", serde_json::json!({}));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            pin_tiles,
            launch_pin,
            hide_menu,
            now_playing_close,
            list_windows,
            focus_window,
            close_window,
            list_displays,
            display_change,
            keep_display,
            revert_display,
            set_hdr,
            minimize_window,
            kill_window,
            mouse_mode,
            set_pointer,
            open_keyboard,
            close_keyboard,
            osk_type,
            osk_key,
            get_volume,
            set_volume,
            set_mute,
            list_outputs,
            set_output,
            power_action,
            bt_scan,
            bt_pair,
            discord_show,
            discord_hide,
            discord_key,
            service_tiles,
            open_service,
            open_cast,
            ambient_art,
            wake_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Steam Potato");
}
