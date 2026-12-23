//! What happens when: the combo opens or hides the menu, the keyboard and
//! media player come and go, low-battery pop-ups, and stepping aside for
//! Steam Big Picture.

mod keyboard;
mod toasts;
mod webviews;

pub use keyboard::{close_keyboard, open_keyboard, osk_key, osk_type};
pub use toasts::{low_battery, mode_toast, toast};
pub use webviews::{close_media, discord_key, discord_type, hide_discord, open_youtube, show_discord};

use crate::state::{self, Mode, NowPlaying};
use crate::win::{display, wins};
use std::time::Duration;
use tauri::Manager;

const BIG_PICTURE_TITLE: &str = "Steam Big Picture Mode";

/// The menu's window. Looked up as a plain window: once the Discord panel is
/// added to it, Tauri no longer counts it as a single-webview window, and
/// get_webview_window("main") returns nothing (#55: the menu could then
/// neither hide nor show).
fn main_window() -> Option<tauri::Window> {
    state::app()?.get_window("main")
}

/// Combo pressed: open the menu, or close whatever is open.
pub fn toggle_menu() {
    let mode = state::mode();
    let visible = main_hwnd().is_some_and(wins::is_visible);
    crate::log::line(&format!("combo: mode={mode:?} menu visible={visible}"));
    match mode {
        Mode::Hidden | Mode::Mouse => show_menu(),
        Mode::Menu | Mode::Pointer => hide_menu(true),
        Mode::Keyboard => close_keyboard(),
        Mode::Media => close_media(),
    }
}

pub fn show_menu() {
    crate::log::line("show_menu: start");
    // Remember what was in front, for the Now Playing card.
    if let Some(w) = wins::foreground() {
        if !w.title.contains(BIG_PICTURE_TITLE) && !wins::is_shell(&w.exe) && !w.title.trim().is_empty() {
            let since = wins::started_secs_ago(w.pid);
            state::set_now_playing(Some(NowPlaying {
                hwnd: w.hwnd,
                pid: w.pid,
                title: w.title,
                exe: w.exe,
                icon: w.icon,
                tint: w.tint,
                since_secs: since,
            }));
        }
    } else if let Some(np) = state::now_playing() {
        if !wins::is_alive(np.hwnd) {
            state::set_now_playing(None);
        }
    }
    let Some(win) = main_window() else {
        crate::log::line("show_menu: no menu window");
        return;
    };
    let gen = MENU_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    *HIDDEN_AT.lock().unwrap() = None;
    SHOWING.store(true, std::sync::atomic::Ordering::SeqCst);
    let app = state::app().cloned();
    crate::log::line("show_menu: asking the main thread to show");
    // Window calls must run on the main thread.
    let _ = win.clone().run_on_main_thread(move || {
        if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
            return;
        }
        crate::log::line("show_menu: main thread showing");
        let _ = win.show();
        let _ = win.set_fullscreen(true);
        crate::memory::menu_asleep(false);
        let _ = win.set_focus();
        drop(app);
    });
    // Take the foreground off the main thread (it waits and retries), with
    // the stronger route if a game or overlay holds on to it (#47). Only call
    // it shown once Windows really has the menu in front.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
            return;
        }
        crate::log::line("show_menu: bringing to front");
        // If the window was hidden behind the toolkit's back, its show did
        // nothing: show it directly.
        if let Some(h) = main_hwnd().filter(|h| !wins::is_visible(*h)) {
            crate::log::line("show_menu: window still hidden after show, showing directly");
            wins::force_show(h);
        }
        let front = main_hwnd().is_some_and(wins::force_focus);
        let fg = wins::foreground_label();
        crate::log::line(&format!("show_menu: in front={front} (foreground now: {fg})"));
        if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
            return;
        }
        SHOWING.store(false, std::sync::atomic::Ordering::SeqCst);
        if front {
            // Now that the window is in front, hand keyboard focus to the page.
            if let Some(win) = main_window() {
                let w = win.clone();
                let _ = win.run_on_main_thread(move || {
                    if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) == gen {
                        let _ = w.set_focus();
                    }
                });
            }
            state::set_mode(Mode::Menu);
            state::emit_main("shown", serde_json::json!({}));
        } else {
            if let Some(h) = main_hwnd() {
                hide_hard(h);
            }
            state::set_mode(Mode::Hidden);
            toast("Couldn't bring the menu forward", "Try Back + Start again, or press Alt+Tab");
        }
    });
}

/// Hide the menu. With `resume`, put the Now Playing app back in front.
pub fn hide_menu(resume: bool) {
    let gen = MENU_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    SHOWING.store(false, std::sync::atomic::Ordering::SeqCst);
    hide_discord();
    // The Phone card may still be open behind the hidden menu: stop pairing.
    crate::remote::close_pairing();
    if let Some(win) = main_window() {
        let w = win.clone();
        let _ = win.run_on_main_thread(move || {
            if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
                return;
            }
            let _ = w.hide();
            crate::memory::menu_asleep(true);
        });
    }
    state::set_mode(Mode::Hidden);
    *HIDDEN_AT.lock().unwrap() = Some(std::time::Instant::now());
    // Make sure it really went: if the window is still up a moment later,
    // hide it straight through Win32. (Right after leaving the Discord tab,
    // hiding Discord's panel can hand focus back and undo the hide.)
    std::thread::spawn(move || {
        for wait in [150, 550, 1300] {
            std::thread::sleep(Duration::from_millis(wait));
            if MENU_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen
                || SHOWING.load(std::sync::atomic::Ordering::SeqCst)
                || !matches!(state::mode(), Mode::Hidden | Mode::Mouse)
            {
                return;
            }
            sweep_hidden(&format!("hide_menu +{wait} ms"));
        }
    });
    if resume {
        if let Some(np) = state::now_playing() {
            if wins::is_alive(np.hwnd) {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(60));
                    wins::focus(wins::hwnd(np.hwnd));
                });
            }
        }
    }
}

/// When the menu was last hidden. Focus that arrives just after a hide is
/// left over from it (Discord's panel going away), not the user coming back.
static HIDDEN_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

pub fn just_hidden() -> bool {
    HIDDEN_AT.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(2))
}

/// Bumped on every show_menu() and hide_menu(), so an older show or hide
/// thread never undoes a newer one.
static MENU_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A show is under way: the watchdog leaves the window alone meanwhile.
static SHOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hide a window of ours right now through Win32 and, for the menu, also
/// through the toolkit, so its next show isn't skipped as already visible.
fn hide_hard(h: windows::Win32::Foundation::HWND) {
    wins::force_hide(h);
    if main_hwnd() == Some(h) {
        if let Some(win) = main_window() {
            let w = win.clone();
            let _ = win.run_on_main_thread(move || {
                let _ = w.hide();
            });
        }
    }
}

/// The menu window's handle. Read once and kept: asking Tauri for it waits
/// on the main thread, which would stall the caller if that thread is busy.
static MAIN_HWND: std::sync::OnceLock<isize> = std::sync::OnceLock::new();

pub(super) fn main_hwnd() -> Option<windows::Win32::Foundation::HWND> {
    if let Some(h) = MAIN_HWND.get() {
        return Some(wins::hwnd(*h));
    }
    let h = main_window()?.hwnd().ok()?.0 as isize;
    Some(wins::hwnd(*MAIN_HWND.get_or_init(|| h)))
}

/// When the main (window) thread last ran a task, for the heartbeat.
static MAIN_BEAT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Log when the main thread stops answering: every window change goes
/// through it, so if it hangs the menu can neither hide nor show.
pub fn main_thread_heartbeat() {
    let _ = main_hwnd(); // cache the handle while the main thread is fresh
    std::thread::spawn(|| {
        let mut stuck_logged = false;
        loop {
            if let Some(app) = state::app() {
                let _ = app.run_on_main_thread(|| {
                    *MAIN_BEAT.lock().unwrap() = Some(std::time::Instant::now());
                });
            }
            std::thread::sleep(Duration::from_millis(1000));
            let age = MAIN_BEAT.lock().unwrap().map(|t| t.elapsed());
            match age {
                Some(a) if a > Duration::from_secs(3) && !stuck_logged => {
                    crate::log::line(&format!("main thread not answering for {:.1} s", a.as_secs_f32()));
                    stuck_logged = true;
                }
                Some(a) if a <= Duration::from_secs(3) && stuck_logged => {
                    crate::log::line("main thread answering again");
                    stuck_logged = false;
                }
                _ => {}
            }
        }
    });
}

/// Windows tab: hide the menu for real, then bring the picked window to the
/// front. If it won't come forward, stay in the menu and say so, so the app is
/// never in hidden mode with the menu still showing.
pub fn switch_to(target: isize) {
    hide_menu(false);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        if let Some(h) = main_hwnd() {
            if wins::is_visible(h) {
                hide_hard(h);
            }
        }
        if !wins::is_alive(target) || !wins::focus(wins::hwnd(target)) {
            show_menu();
            state::emit_main("note", serde_json::json!({ "text": "Couldn't switch to that window." }));
        }
    });
}

/// While hidden, nothing of ours but the keyboard and pop-ups may stay on
/// screen. Hides the menu window, or any other leftover window of ours (after
/// leaving the Discord tab something stayed up once), and logs what it was.
fn sweep_hidden(when: &str) {
    let Some(app) = state::app() else { return };
    // The keyboard, pop-ups (labels toast-N) and the YouTube player may stay.
    let keep: Vec<_> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| label == "osk" || label == "media" || label.starts_with("toast"))
        .filter_map(|(_, w)| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .collect();
    for (h, title, class) in wins::own_visible() {
        // Only our own menu-type windows. Tauri's helper windows (its event
        // target and the like) must never be touched: hiding them stopped the
        // combo and the tray from reopening the menu. Message boxes stay too.
        if keep.contains(&(h.0 as isize)) || class != "Tauri Window" {
            continue;
        }
        crate::log::line(&format!("{when}: still on screen while hidden: '{title}' ({class}), hiding"));
        hide_hard(h);
    }
}

/// Keep the mode honest: the menu in front means menu mode, and hidden mode
/// means the menu really is hidden. Called from the watcher loop.
fn check_mode_matches_window(stale: &mut u8) {
    let Some(h) = main_hwnd() else { return };
    if SHOWING.load(std::sync::atomic::Ordering::Relaxed) {
        *stale = 0;
        return;
    }
    let mode = state::mode();
    if !matches!(mode, Mode::Hidden | Mode::Mouse) {
        *stale = 0;
        return;
    }
    if !wins::is_visible(h) {
        // The menu is hidden, but make sure nothing else of ours lingers.
        if !just_hidden() {
            sweep_hidden("watchdog");
        }
        *stale = 0;
        return;
    }
    if wins::is_front(h) && !just_hidden() {
        crate::memory::menu_asleep(false);
        state::set_mode(Mode::Menu);
        state::emit_main("shown", serde_json::json!({}));
        *stale = 0;
    } else {
        // Seen twice in a row (not just mid-show): hide it.
        *stale += 1;
        if *stale >= 2 {
            hide_hard(h);
            *stale = 0;
        }
    }
}

/// Hide the menu and let the pad drive the Windows mouse.
pub fn mouse_mode() {
    hide_menu(true);
    state::set_mode(Mode::Mouse);
}

// ---------- Big Picture ----------

/// Watch for Big Picture. When it comes to the front, the menu gets out of the way.
pub fn watch_big_picture() {
    std::thread::spawn(|| {
        let mut was_front = false;
        let mut was_open = false;
        // Was Big Picture in front at the last look before it closed?
        let mut was_in_use = false;
        let mut stale = 0u8;
        let mut slept_before = wins::slept_ms();
        // Wall-clock time at the end of the last look, and how long that
        // look's own work took (a stall on the main thread shows up there).
        let mut last_wall = std::time::SystemTime::now();
        let mut last_work = Duration::ZERO;
        // Set when the PC wakes from sleep; cleared once the menu is shown.
        let mut show_after_wake = false;
        loop {
            // The PC slept since the last look (Windows' own count of time
            // asleep went up; a wall-clock gap also came from clock changes and
            // stalls, and popped the menu over games). On wake the menu comes
            // to the front, as a console's home screen would, once the PC is
            // unlocked (nothing can take the front over the lock screen).
            let work_started = std::time::Instant::now();
            let slept = wins::slept_ms();
            // Backup for PCs whose sleep Windows doesn't count that way
            // (Modern Standby): the clock moved far more than this loop's
            // own sleep and work explain.
            let gap = std::time::SystemTime::now().duration_since(last_wall).unwrap_or_default();
            let unexplained = gap.saturating_sub(last_work + Duration::from_millis(700));
            if slept.saturating_sub(slept_before) > 2_000 || unexplained > Duration::from_secs(20) {
                crate::log::line(&format!(
                    "wake: PC was asleep (counted {} s, unexplained gap {} s); menu shows once unlocked",
                    slept.saturating_sub(slept_before) / 1000,
                    unexplained.as_secs()
                ));
                show_after_wake = true;
            }
            slept_before = slept;
            if show_after_wake && !wins::session_locked() {
                show_after_wake = false;
                // Big Picture comes first, as everywhere else: leave it in front.
                if state::big_picture() {
                    crate::log::line("wake: unlocked, Big Picture is open, menu stays hidden");
                } else {
                    crate::log::line("wake: unlocked, showing the menu");
                    std::thread::sleep(Duration::from_millis(800));
                    show_menu();
                }
            }
            check_mode_matches_window(&mut stale);
            crate::memory::check_discord();
            let open = wins::find_title(BIG_PICTURE_TITLE);
            let front = open.map(wins::is_foreground).unwrap_or(false);
            state::set_big_picture(open.is_some());
            if front && !was_front && matches!(state::mode(), Mode::Menu | Mode::Pointer) {
                hide_menu(false);
                toast("Steamed Potato stepped aside", "Big Picture is in charge. Hold Back + Start for the menu.");
            }
            // Big Picture closed while you were in it: come back, as a console would.
            // If you had moved on to another app, stay out of its way.
            if was_open && open.is_none() && state::mode() == Mode::Hidden {
                if was_in_use {
                    show_menu();
                } else {
                    crate::log::line("big picture closed while another app was in front: menu stays hidden");
                }
            }
            if open.is_some() {
                was_in_use = front;
            }
            was_open = open.is_some();
            was_front = front;
            last_work = work_started.elapsed();
            last_wall = std::time::SystemTime::now();
            std::thread::sleep(Duration::from_millis(700));
        }
    });
}

/// Open Big Picture and step aside.
pub fn open_big_picture() {
    hide_menu(false);
    crate::win::apps::shell_open("steam://open/bigpicture", "");
}

// ---------- Display layout ----------

/// The layout from just before the last change, until it's kept or undone.
static DISPLAY_UNDO: std::sync::Mutex<Option<(u64, display::Snapshot)>> = std::sync::Mutex::new(None);
static DISPLAY_TOKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const DISPLAY_KEEP_SECS: u64 = 15;

/// Change the layout, then put it back by itself unless `keep_display`
/// comes within 15 s, so a screen that's off can't leave you in the dark.
pub fn display_change(kind: &str, id: &str) -> bool {
    let Some(before) = display::snapshot() else { return false };
    let ok = match kind {
        "primary" => display::set_primary(id),
        "only" => display::only(id),
        "extend" | "duplicate" => display::set_mode(kind),
        _ => false,
    };
    crate::log::line(&format!("display_change {kind} {id}: {ok}"));
    if !ok {
        return false;
    }
    let token = DISPLAY_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    *DISPLAY_UNDO.lock().unwrap() = Some((token, before));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(800));
        menu_to_main_display();
        std::thread::sleep(Duration::from_secs(DISPLAY_KEEP_SECS) - Duration::from_millis(800));
        let undo = {
            let mut g = DISPLAY_UNDO.lock().unwrap();
            if g.as_ref().is_some_and(|(t, _)| *t == token) { g.take() } else { None }
        };
        if let Some((_, snap)) = undo {
            display::revert(&snap);
            crate::log::line("display_change: no answer, reverted");
            std::thread::sleep(Duration::from_millis(800));
            menu_to_main_display();
            state::emit_main("display-reverted", serde_json::json!({}));
        }
    });
    true
}

pub fn keep_display() {
    DISPLAY_UNDO.lock().unwrap().take();
}

pub fn revert_display() {
    let undo = DISPLAY_UNDO.lock().unwrap().take();
    if let Some((_, snap)) = undo {
        display::revert(&snap);
        std::thread::sleep(Duration::from_millis(800));
        menu_to_main_display();
    }
}

/// Put the full-screen menu on whichever screen is main now.
fn menu_to_main_display() {
    let Some(win) = main_window() else { return };
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        let visible = w.is_visible().unwrap_or(false);
        let _ = w.set_fullscreen(false);
        if let Ok(Some(mon)) = w.primary_monitor() {
            let _ = w.set_position(*mon.position());
        }
        if visible {
            let _ = w.set_fullscreen(true);
        }
    });
}
