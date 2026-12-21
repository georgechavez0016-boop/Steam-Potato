//! What happens when: the combo opens or hides the menu, the keyboard and
//! media player come and go, low-battery pop-ups, and stepping aside for
//! Steam Big Picture.

use crate::input::PadInfo;
use crate::state::{self, Mode, NowPlaying};
use crate::win::{inject, wins};
use std::time::Duration;
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

const BIG_PICTURE_TITLE: &str = "Steam Big Picture Mode";
/// A smart-TV browser name, which makes youtube.com/tv serve its TV layout.
const TV_USER_AGENT: &str = "Mozilla/5.0 (SMART-TV; LINUX; Tizen 6.5) AppleWebKit/537.36 (KHTML, like Gecko) 85.0.4183.93/6.5 TV Safari/537.36";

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
    let app = state::app().cloned();
    crate::log::line("show_menu: asking the main thread to show");
    // Window calls must run on the main thread.
    let _ = win.clone().run_on_main_thread(move || {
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
    SHOWING.store(true, std::sync::atomic::Ordering::Relaxed);
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(50));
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
        SHOWING.store(false, std::sync::atomic::Ordering::Relaxed);
        if front {
            // Now that the window is in front, hand keyboard focus to the page.
            if let Some(win) = main_window() {
                let w = win.clone();
                let _ = win.run_on_main_thread(move || {
                    let _ = w.set_focus();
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
    hide_discord();
    if let Some(win) = main_window() {
        let w = win.clone();
        let _ = win.run_on_main_thread(move || {
            let _ = w.hide();
            crate::memory::menu_asleep(true);
        });
    }
    state::set_mode(Mode::Hidden);
    *HIDDEN_AT.lock().unwrap() = Some(std::time::Instant::now());
    // Make sure it really went: if the window is still up a moment later,
    // hide it straight through Win32. (Right after leaving the Discord tab,
    // hiding Discord's panel can hand focus back and undo the hide.)
    std::thread::spawn(|| {
        for wait in [150, 550, 1300] {
            std::thread::sleep(Duration::from_millis(wait));
            if !matches!(state::mode(), Mode::Hidden | Mode::Mouse) {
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

fn main_hwnd() -> Option<windows::Win32::Foundation::HWND> {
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

// ---------- On-screen keyboard ----------

pub fn open_keyboard() {
    let Some(app) = state::app() else { return };
    let Some(osk) = app.get_webview_window("osk") else { return };
    let prev = state::mode();
    if prev == Mode::Keyboard {
        return;
    }
    state::set_keyboard_return(prev);
    TYPING_TO_DISCORD.store(false, std::sync::atomic::Ordering::Relaxed);
    // Typing goes to the window in front, so it must stay the one the user
    // was in; showing our keyboard window can take the foreground (#56).
    let before = wins::foreground_hwnd().map(|h| h.0 as isize);
    let o = osk.clone();
    let _ = osk.run_on_main_thread(move || {
        // Bottom of the screen the menu is on, full width, 42% of the height.
        if let Ok(Some(mon)) = o.current_monitor().or_else(|_| o.primary_monitor()) {
            let scale = mon.scale_factor();
            let size = mon.size().to_logical::<f64>(scale);
            let pos = mon.position().to_logical::<f64>(scale);
            let h = (size.height * 0.42).round();
            let _ = o.set_size(LogicalSize::new(size.width, h));
            let _ = o.set_position(LogicalPosition::new(pos.x, pos.y + size.height - h));
        }
        no_activate(&o);
        let _ = o.show();
        if let Some(h) = before {
            if wins::foreground_hwnd().map(|f| f.0 as isize) != Some(h) {
                crate::log::line("open_keyboard: keyboard took the foreground, handing it back");
                wins::focus(wins::hwnd(h));
            }
        }
    });
    state::set_mode(Mode::Keyboard);
    state::emit_to("osk", "opened", serde_json::json!({ "theme": state::config().theme }));
}

pub fn close_keyboard() {
    TYPING_TO_DISCORD.store(false, std::sync::atomic::Ordering::Relaxed);
    if let Some(osk) = state::app().and_then(|a| a.get_webview_window("osk")) {
        let _ = osk.hide();
    }
    if state::mode() != Mode::Keyboard {
        return;
    }
    let back = state::keyboard_return();
    state::set_mode(if back == Mode::Keyboard { Mode::Hidden } else { back });
}

/// Keep the keyboard from taking focus, so typing goes to the app behind it.
fn no_activate(w: &tauri::WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    if let Ok(h) = w.hwnd() {
        unsafe {
            let h = windows::Win32::Foundation::HWND(h.0);
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0) as isize);
        }
    }
}

/// A key from the on-screen keyboard.
/// True while the keyboard was opened by Discord's "Type a message": text then
/// goes straight into Discord's message box instead of as faked key presses
/// (the first faked letter got lost there, #56).
static TYPING_TO_DISCORD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn typing_to_discord() -> bool {
    TYPING_TO_DISCORD.load(std::sync::atomic::Ordering::Relaxed)
}

/// Text from the on-screen keyboard.
pub fn osk_type(text: &str) {
    if typing_to_discord() {
        discord_edit(DiscordEdit::Text(text.to_string()));
    } else {
        inject::type_text(text);
    }
}

/// Run an editing command in Discord's message box (insertText, delete).
/// What the on-screen keyboard does in Discord's message box.
enum DiscordEdit { Text(String), Key(&'static str), ShiftKey(&'static str) }

/// Focuses Discord's message box, then types or presses a key there as real
/// (trusted) input through WebView2's DevTools protocol (#56).
fn discord_edit(edit: DiscordEdit) {
    let Some(app) = state::app().cloned() else { return };
    let focus = "(()=>{const b=document.querySelector('[role=textbox][data-slate-editor]')||document.querySelector('[role=textbox]');\
         if(b&&document.activeElement!==b)b.focus();})()";
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(wv) = a.get_webview(DISCORD_LABEL) else {
            crate::log::line("discord edit: no Discord panel");
            return;
        };
        let _ = wv.eval(focus);
        match edit {
            DiscordEdit::Text(t) => crate::win::cdp::insert_text(&wv, &t),
            DiscordEdit::Key(k) => {
                crate::log::line(&format!("discord: {k} via devtools"));
                crate::win::cdp::press(&wv, k, false);
            }
            DiscordEdit::ShiftKey(k) => crate::win::cdp::press(&wv, k, true),
        }
    });
}

pub fn osk_key(name: &str) {
    if typing_to_discord() {
        match name {
            "backspace" => return discord_edit(DiscordEdit::Key("Backspace")),
            "space" => return discord_edit(DiscordEdit::Text(" ".into())),
            "enter" => return discord_edit(DiscordEdit::Key("Enter")),
            "newline" => return discord_edit(DiscordEdit::ShiftKey("Enter")),
            _ => {}
        }
    }
    match name {
        "backspace" => inject::key(inject::VK_BACK),
        "enter" => inject::key(inject::VK_RETURN),
        // Shift+Enter: a new line in chat boxes that send on Enter.
        "newline" => inject::chord(&[inject::VK_SHIFT], inject::VK_RETURN),
        "tab" => inject::key(inject::VK_TAB),
        "left" => inject::key(inject::VK_LEFT),
        "right" => inject::key(inject::VK_RIGHT),
        "space" => inject::type_text(" "),
        "escape" => inject::key(inject::VK_ESCAPE),
        _ => {}
    }
}

// ---------- YouTube TV ----------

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

const DISCORD_LABEL: &str = "discord";

/// Show Discord's web app inside the given rectangle of the menu (logical px).
pub fn show_discord(x: f64, y: f64, w: f64, h: f64) {
    let Some(app) = state::app().cloned() else { return };
    let a = app.clone();
    // Build off the main thread: creating a webview waits on the main thread,
    // so doing it there (or in a sync command) hangs the app.
    drop(app);
    crate::memory::discord_hidden(false);
    std::thread::spawn(move || {
        let Some(win) = a.get_window("main") else { return };
        // The menu is drawn for 1080p and scaled to the screen; zoom Discord
        // the same way on bigger logical screens (a 4K TV at 100%), so its text
        // isn't half the size of the menu around it. Never below 100%.
        let zoom = win
            .inner_size()
            .ok()
            .zip(win.scale_factor().ok())
            .map(|(s, f)| s.to_logical::<f64>(f))
            .map(|s| (s.width / 1920.0).min(s.height / 1080.0).max(1.0))
            .unwrap_or(1.0);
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
        TYPING_TO_DISCORD.store(true, std::sync::atomic::Ordering::Relaxed);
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

// ---------- Pop-ups ----------

/// A small pop-up in the top-right corner that never takes focus, shown even over games.
pub fn toast(title: &str, body: &str) {
    *LAST_TOAST.lock().unwrap() = Some(std::time::Instant::now());
    show_toast(title, body, 7000, false);
}

static LAST_TOAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// A smaller, shorter pop-up naming the control mode. Skipped while a
/// regular pop-up (low battery, Big Picture) is still on screen.
pub fn mode_toast(title: &str, body: &str) {
    if LAST_TOAST.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(7)) {
        return;
    }
    show_toast(title, body, 2500, true);
}

static TOAST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("");
    host == "discord.com" || host.ends_with(".discord.com")
}

// ---------- Display layout ----------

use crate::win::display;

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
