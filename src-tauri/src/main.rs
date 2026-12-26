// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod commands;
mod config;
mod input;
mod input_nav;
mod log;
mod memory;
mod migrate;
mod remote;
mod settings;
mod state;
mod steamfix;
mod steamfix_edit;
mod updates;
mod vdf;
mod win;

use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use win::{apps, wins};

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
        "nowPlaying": state::now_playing().filter(|np| wins::is_alive(np.hwnd)),
        "mode": state::mode(),
        "bigPicture": state::big_picture(),
        "ambientMinutes": cfg.ambient_minutes,
        "theme": cfg.theme,
        "pcName": cfg.pc_name,
        "combo": cfg.combo,
    })
}

#[tauri::command]
async fn pin_tiles() -> Value {
    json!(apps::pin_tiles(&state::config().pins))
}

#[tauri::command]
async fn pickable_apps() -> Value {
    json!(apps::pickable(&state::config().pins))
}

#[tauri::command]
async fn pickable_icons(ids: Vec<String>) -> Value {
    json!(ids.iter().map(|id| apps::pickable_icon(id)).collect::<Vec<_>>())
}

/// Pin a picker entry to Home, at the end. False if it's unknown or already pinned.
#[tauri::command]
async fn pin_app(id: String) -> bool {
    let Some(pin) = apps::pin_for(&id) else { return false };
    let mut added = false;
    state::update_config(|c| {
        if !c.pins.iter().any(|p| p.target.eq_ignore_ascii_case(&pin.target)) {
            c.pins.push(pin);
            added = true;
        }
    });
    added
}

/// Take a tile off Home. Returns its name, or null if there was no such tile.
#[tauri::command]
async fn unpin(index: usize) -> Option<String> {
    let mut name = None;
    state::update_config(|c| {
        if index < c.pins.len() {
            name = Some(c.pins.remove(index).name);
        }
    });
    name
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
            let ok = apps::shell_open(t, &pin.args);
            // Most Windows apps need a mouse: the pad drives the cursor
            // (per tile, Y switches it); Back + Start brings the menu back.
            if ok && pin.opens_in_mouse() {
                state::set_mode(state::Mode::Mouse);
            }
            ok
        }
    }
}

/// Y on a Home tile: switch whether it opens in Mouse mode. Returns the new
/// setting, or null if there's no such tile.
#[tauri::command]
async fn toggle_pin_mouse(index: usize) -> Option<bool> {
    let mut now = None;
    state::update_config(|c| {
        if let Some(p) = c.pins.get_mut(index) {
            let on = !p.opens_in_mouse();
            p.mouse = Some(on);
            now = Some(on);
        }
    });
    now
}

/// Move a Home tile one place left (-1) or right (+1). Returns its new index.
#[tauri::command]
async fn move_pin(index: usize, step: i32) -> Option<usize> {
    let mut now = None;
    state::update_config(|c| {
        let to = index as i64 + step as i64;
        if index < c.pins.len() && to >= 0 && (to as usize) < c.pins.len() {
            c.pins.swap(index, to as usize);
            now = Some(to as usize);
        }
    });
    now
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
        clear_now_playing_when_gone(np.hwnd);
        true
    };
    if force {
        state::set_now_playing(None);
    }
    ok
}

/// A polite close may take a moment, or wait on a "save changes?" prompt, so
/// watch the window for up to a minute and clear the card as soon as it's gone.
fn clear_now_playing_when_gone(h: isize) {
    std::thread::spawn(move || {
        for _ in 0..240 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if state::now_playing().map_or(true, |np| np.hwnd != h) {
                return;
            }
            if !wins::is_alive(h) {
                state::set_now_playing(None);
                return;
            }
        }
    });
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
    clear_now_playing_when_gone(hwnd);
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

fn main() {
    // Before the log, settings or any web view open the folders.
    migrate::carry_over_old_folders();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {
            // Starting it again just opens the menu.
            actions::show_menu();
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--startup"])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| setup(app))
        .on_window_event(on_window_event);
    with_commands(builder)
        .run(tauri::generate_context!())
        .expect("error while running Steamed Potato");
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    state::init(app.handle().clone());
    // Open at sign-in, as George asked. Users can turn it off in Windows' Startup apps.
    // Re-register every start so the Run entry points at this copy of the exe
    // (a newer preview unzipped elsewhere used to keep starting the old one).
    // No sign-in scheduled task: Microsoft Defender flags an unsigned app that
    // makes one (Behavior:Win32/Persistence.A!ml) and quarantines it.
    if state::config().start_with_windows {
        let _ = app.autolaunch().enable();
    }
    // Startup entries left from the old "Steam Potato" name; off the UI thread.
    std::thread::spawn(migrate::remove_old_name_entries);
    let up = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000;
    crate::log::line(&format!("start: Windows has been up {up} s"));
    build_tray(app)?;
    apps::warm_up();
    input::spawn();
    actions::watch_big_picture();
    actions::main_thread_heartbeat();
    updates::spawn_checker();
    win::media::start_watch();
    // Listen for paired phones again (not before anyone has paired one).
    std::thread::spawn(remote::start_if_paired);
    open_at_start(std::env::args().any(|a| a == "--startup"));
    Ok(())
}

/// The tray icon: Open menu and Quit.
fn build_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open menu", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Steamed Potato", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().cloned().expect("icon"))
        .tooltip("Steamed Potato: hold Back + Start for the menu")
        .menu(&menu)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => {
                log::line("tray: Open menu");
                actions::show_menu();
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// Starting with Windows: open into the menu unless Big Picture already has the screen.
fn open_at_start(startup: bool) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(if startup { 1500 } else { 200 }));
        if !state::big_picture() {
            actions::show_menu();
        }
        if let Some(why) = config::load_error() {
            actions::toast("Settings file has a mistake", &format!("{why} A copy is in config.broken.json."));
        }
    });
}

fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    let main = window.label() == "main";
    match event {
        // Closing the menu window hides it; the app keeps running in the tray.
        tauri::WindowEvent::CloseRequested { api, .. } if main => {
            api.prevent_close();
            actions::hide_menu(true);
        }
        // The menu came back by Alt+Tab, the taskbar or a click: the
        // controller should drive it, same as after Back + Start.
        tauri::WindowEvent::Focused(true) if main && !actions::just_hidden() => {
            memory::menu_asleep(false);
            if matches!(state::mode(), state::Mode::Hidden | state::Mode::Mouse) {
                state::set_mode(state::Mode::Menu);
                state::emit_main("shown", serde_json::json!({}));
            }
        }
        _ => {}
    }
}

/// Every command the menu's JavaScript can call.
fn with_commands(b: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    b.invoke_handler(tauri::generate_handler![
        get_state,
        pin_tiles,
        launch_pin,
        toggle_pin_mouse,
        move_pin,
        pickable_apps,
        pickable_icons,
        pin_app,
        unpin,
        hide_menu,
        now_playing_close,
        commands::media_now,
        commands::media_control,
        commands::media_open,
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
        commands::mouse_mode,
        commands::set_pointer,
        commands::open_keyboard,
        commands::close_keyboard,
        commands::osk_type,
        commands::osk_key,
        commands::get_volume,
        commands::set_volume,
        commands::set_mute,
        commands::list_outputs,
        commands::set_output,
        commands::power_action,
        commands::bt_scan,
        commands::bt_pair,
        commands::discord_show,
        commands::discord_hide,
        commands::discord_key,
        commands::discord_type,
        commands::service_tiles,
        commands::open_service,
        commands::open_cast,
        commands::ambient_art,
        commands::wake_report,
        commands::get_settings,
        commands::set_setting,
        commands::diagnostics,
        commands::copy_diagnostics,
        commands::flush_dns,
        commands::network_status,
        commands::steam_running,
        commands::close_steam,
        commands::steam_fix_status,
        commands::steam_fix,
        commands::update_status,
        commands::check_updates,
        commands::install_update,
        commands::skip_update,
        commands::update_later,
        commands::phone_pairing,
        commands::phone_forget,
    ])
}
