//! Shared app state: the current mode, settings, connected controllers, and
//! a handle to the Tauri app so any thread can talk to the UI.

use crate::config::{self, Config};
use crate::input::PadInfo;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use tauri::{AppHandle, Emitter};

/// What the controller is driving right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Menu hidden. Only the combo is watched.
    Hidden = 0,
    /// Menu on screen, moved with focus.
    Menu = 1,
    /// Menu on screen, driven with a cursor (Discord tab).
    Pointer = 2,
    /// Menu hidden, the pad moves the Windows mouse.
    Mouse = 3,
    /// On-screen keyboard open over whatever has focus.
    Keyboard = 4,
    /// YouTube's TV layout full screen; buttons become keys.
    Media = 5,
}

impl Mode {
    fn from_u8(v: u8) -> Mode {
        match v {
            1 => Mode::Menu,
            2 => Mode::Pointer,
            3 => Mode::Mouse,
            4 => Mode::Keyboard,
            5 => Mode::Media,
            _ => Mode::Hidden,
        }
    }
    pub fn uses_pointer(self) -> bool {
        matches!(self, Mode::Pointer | Mode::Mouse)
    }
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static MODE: AtomicU8 = AtomicU8::new(0);
/// The mode to go back to when the keyboard closes.
static KEYBOARD_RETURN: AtomicU8 = AtomicU8::new(0);
static BIG_PICTURE: AtomicBool = AtomicBool::new(false);
static CONFIG: OnceLock<RwLock<Config>> = OnceLock::new();
static CONTROLLERS: Mutex<Vec<PadInfo>> = Mutex::new(Vec::new());
static NOW_PLAYING: Mutex<Option<NowPlaying>> = Mutex::new(None);

/// The app that was in front when the menu opened.
#[derive(Clone, Debug, Serialize)]
pub struct NowPlaying {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub exe: String,
    pub icon: String,
    pub tint: String,
    pub since_secs: u64,
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
    let _ = CONFIG.set(RwLock::new(config::load()));
}

pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

pub fn mode() -> Mode {
    Mode::from_u8(MODE.load(Ordering::Relaxed))
}

pub fn set_mode(m: Mode) {
    let old = MODE.swap(m as u8, Ordering::Relaxed);
    if old != m as u8 {
        // Leaving a cursor mode for focus navigation: park the cursor so it
        // doesn't hang over the menu (the Discord panel shows it otherwise).
        let was_pointer = matches!(Mode::from_u8(old), Mode::Pointer | Mode::Mouse);
        if was_pointer && !m.uses_pointer() {
            crate::win::inject::release_mouse_buttons();
        }
        if was_pointer && matches!(m, Mode::Menu | Mode::Hidden | Mode::Media) {
            crate::win::inject::park_cursor();
        }
        emit_main("mode", serde_json::json!({ "mode": m }));
        announce_mode();
    }
}

static MODE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static LAST_ANNOUNCED: AtomicU8 = AtomicU8::new(u8::MAX);

/// Show a short pop-up naming the new control mode. Waits a moment so a
/// quick chain of changes (hide, then mouse mode) shows only where it ended.
fn announce_mode() {
    if !config().mode_toasts {
        return;
    }
    let gen = MODE_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(350));
        if MODE_GEN.load(Ordering::Relaxed) != gen {
            return;
        }
        let m = mode();
        if LAST_ANNOUNCED.swap(m as u8, Ordering::Relaxed) == m as u8 {
            return;
        }
        let (title, body) = match m {
            Mode::Menu => ("Menu", "D-pad or stick moves · A select · B back"),
            Mode::Pointer => ("Pointer", "Stick or trackpad moves · A click · X right-click · B back"),
            Mode::Mouse => ("Mouse mode", "Stick moves · A click · X right-click · Y keyboard · B menu"),
            Mode::Keyboard => ("Keyboard", "A type · B backspace · Y close"),
            Mode::Media => ("Media", "Buttons control the player · Back + Start for the menu"),
            Mode::Hidden => ("Controller back to your game", "Hold Back + Start for the menu"),
        };
        crate::actions::mode_toast(title, body);
    });
}

pub fn set_keyboard_return(m: Mode) {
    KEYBOARD_RETURN.store(m as u8, Ordering::Relaxed);
}

pub fn keyboard_return() -> Mode {
    Mode::from_u8(KEYBOARD_RETURN.load(Ordering::Relaxed))
}

pub fn config() -> Config {
    CONFIG.get().map(|c| c.read().unwrap().clone()).unwrap_or_default()
}

pub fn update_config(f: impl FnOnce(&mut Config)) {
    if let Some(c) = CONFIG.get() {
        let mut cfg = c.write().unwrap();
        f(&mut cfg);
        if config::load_error().is_some() {
            return;
        }
        if let Err(e) = config::save(&cfg) {
            crate::log::line(&format!("config.json: couldn't save: {e}"));
        }
    }
}

pub fn big_picture() -> bool {
    BIG_PICTURE.load(Ordering::Relaxed)
}

pub fn set_big_picture(on: bool) {
    if BIG_PICTURE.swap(on, Ordering::Relaxed) != on {
        emit_main("big-picture", serde_json::json!({ "open": on }));
    }
}

pub fn controllers() -> Vec<PadInfo> {
    CONTROLLERS.lock().unwrap().clone()
}

pub fn set_controllers(list: Vec<PadInfo>) {
    *CONTROLLERS.lock().unwrap() = list.clone();
    emit_main("controllers", serde_json::to_value(list).unwrap_or_default());
}

pub fn now_playing() -> Option<NowPlaying> {
    NOW_PLAYING.lock().unwrap().clone()
}

pub fn set_now_playing(np: Option<NowPlaying>) {
    *NOW_PLAYING.lock().unwrap() = np.clone();
    emit_main("now-playing", serde_json::to_value(np).unwrap_or_default());
}

pub fn emit_main(event: &str, payload: serde_json::Value) {
    emit_to("main", event, payload);
}

pub fn emit_to(label: &str, event: &str, payload: serde_json::Value) {
    if let Some(app) = APP.get() {
        let _ = app.emit_to(label, event, payload);
    }
}
