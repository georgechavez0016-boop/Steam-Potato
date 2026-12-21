//! On-screen keyboard lifecycle and text/key dispatch (including trusted
//! DevTools input into Discord's message box).

use super::webviews::DISCORD_LABEL;
use crate::state::{self, Mode};
use crate::win::{inject, wins};
use tauri::{LogicalPosition, LogicalSize, Manager};

pub fn open_keyboard() {
    let Some(app) = state::app() else { return };
    let Some(osk) = app.get_webview_window("osk") else { return };
    let prev = state::mode();
    if prev == Mode::Keyboard {
        return;
    }
    state::set_keyboard_return(prev);
    set_typing_to_discord(false);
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
    set_typing_to_discord(false);
    if let Some(osk) = state::app().and_then(|a| a.get_webview_window("osk")) {
        let o = osk.clone();
        let _ = osk.run_on_main_thread(move || {
            let _ = o.hide();
        });
    }
    if state::mode() != Mode::Keyboard {
        return;
    }
    let back = state::keyboard_return();
    state::set_mode(if back == Mode::Keyboard { Mode::Hidden } else { back });
}

/// Keep the keyboard (and pop-ups) from taking focus, so typing goes to the app behind it.
pub(super) fn no_activate(w: &tauri::WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    if let Ok(h) = w.hwnd() {
        unsafe {
            let h = windows::Win32::Foundation::HWND(h.0);
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0) as isize);
        }
    }
}

/// True while the keyboard was opened by Discord's "Type a message": text then
/// goes straight into Discord's message box instead of as faked key presses
/// (the first faked letter got lost there, #56).
static TYPING_TO_DISCORD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(super) fn set_typing_to_discord(on: bool) {
    TYPING_TO_DISCORD.store(on, std::sync::atomic::Ordering::Relaxed);
}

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

/// What the on-screen keyboard does in Discord's message box.
enum DiscordEdit {
    Text(String),
    Key(&'static str),
    ShiftKey(&'static str),
}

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
