//! Button/stick mapping, navigation forwarding, haptics trigger, and phone-remote button routing.

use crate::state::{self, Mode};
use crate::win::inject;
use sdl3_sys::hidapi::{SDL_hid_device, SDL_hid_write};
use std::sync::atomic::{AtomicU8, Ordering};

/// A haptic click waiting to be played: 0 none, 1 tick, 2 click.
static HAPTIC: AtomicU8 = AtomicU8::new(0);

/// Ask for a small click on Steam Controllers (played on the controller thread).
pub fn haptic(strong: bool) {
    if state::config().haptics {
        HAPTIC.store(if strong { 2 } else { 1 }, Ordering::Relaxed);
    }
}

/// Consume the pending haptic click (0 = none, 1 = tick, 2 = click).
pub(crate) fn take_haptic() -> u8 {
    HAPTIC.swap(0, Ordering::Relaxed)
}

/// Play a click through Valve's haptic command report (0x82: side, kind, gain).
/// Side 2 = both pads; kind 1 = tick, 2 = click.
pub(crate) unsafe fn play_haptic(hid: *mut SDL_hid_device, kind: u8, gain: i8) {
    if !hid.is_null() {
        let buf = [0x82u8, 2, kind, gain as u8];
        SDL_hid_write(hid, buf.as_ptr(), buf.len());
    }
}

/// Buttons by SDL's positional numbering (south = bottom face button).
pub(crate) const NAMES: [&str; 22] = [
    "a", "b", "x", "y", "back", "guide", "start", "ls", "rs", "lb", "rb", "up", "down", "left",
    "right", "misc1", "paddle1", "paddle2", "paddle3", "paddle4", "padclick", "misc2",
];

pub(crate) fn button_index(name: &str) -> Option<usize> {
    NAMES.iter().position(|n| *n == name)
}

/// The direction a pad's d-pad or left stick points, if any.
pub(crate) fn direction(down: &[bool; 32], axes: &[i16; 6]) -> Option<&'static str> {
    let lx = axes[0] as f32 / 32767.0;
    let ly = axes[1] as f32 / 32767.0;
    if down[11] || ly < -0.6 {
        Some("up")
    } else if down[12] || ly > 0.6 {
        Some("down")
    } else if down[13] || lx < -0.6 {
        Some("left")
    } else if down[14] || lx > 0.6 {
        Some("right")
    } else {
        None
    }
}

/// A stick's position past the dead zone: (x, y, curve scale), or None inside it.
pub(crate) fn stick(axes: &[i16; 6], ax: usize, ay: usize) -> Option<(f32, f32, f32)> {
    let x = axes[ax] as f32 / 32767.0;
    let y = axes[ay] as f32 / 32767.0;
    let mag = (x * x + y * y).sqrt();
    (mag > 0.18).then(|| (x, y, ((mag - 0.18) / 0.82).powi(2) / mag))
}

/// A button went down or up on a pad.
pub(crate) fn on_button(mode: Mode, b: usize, down: bool, held_ms: u64, in_combo: bool, combo: &[usize], kind: &str, pad_down: &[bool; 32]) {
    let name = NAMES.get(b).copied().unwrap_or("other");
    // Pressing a trackpad down always gets a click under the thumb, in every mode but Hidden.
    if down && mode != Mode::Hidden && matches!(name, "padclick" | "misc2") && kind == "steam" {
        haptic(true);
    }
    match mode {
        Mode::Hidden => {}
        Mode::Mouse | Mode::Pointer => {
            let desktop = mode == Mode::Mouse;
            match name {
                "a" | "padclick" | "misc2" => inject::mouse_button(true, down),
                // Same buttons in both cursor modes: X right-clicks, B leaves.
                "x" => inject::mouse_button(false, down),
                "b" if desktop && down => crate::actions::show_menu(),
                "y" if desktop && down => crate::actions::open_keyboard(),
                _ if !desktop => forward(mode, name, down, held_ms, in_combo, combo, pad_down),
                _ => {}
            }
        }
        _ => forward(mode, name, down, held_ms, in_combo, combo, pad_down),
    }
}

/// Send a press to the menu, the keyboard, or the media player as keys.
fn forward(mode: Mode, name: &'static str, down: bool, held_ms: u64, in_combo: bool, combo: &[usize], pad_down: &[bool; 32]) {
    // Directions come from the repeat logic instead; grip and stick touch sensors are ignored.
    if matches!(name, "up" | "down" | "left" | "right" | "other") {
        return;
    }
    // A combo button fires on release, and only if the combo didn't happen.
    // Start also acts on a short tap's release when it isn't in the combo:
    // holding it is Steam's Desktop Layout long-press.
    if name == "start" && !in_combo {
        if !down && held_ms < 400 {
            on_named(mode, name, true);
        }
        return;
    }
    if in_combo {
        let others_down = combo.iter().any(|&c| pad_down[c]);
        if !down && !others_down && held_ms < 400 {
            on_named(mode, name, true);
        }
        return;
    }
    if down {
        on_named(mode, name, true);
    } else {
        match mode {
            Mode::Keyboard => state::emit_to("osk", "pad-up", serde_json::json!({ "b": name, "ms": held_ms })),
            Mode::Media => {}
            _ => state::emit_main("pad-up", serde_json::json!({ "b": name, "ms": held_ms })),
        }
    }
}

pub(crate) fn on_named(mode: Mode, name: &'static str, _down: bool) {
    match mode {
        Mode::Menu | Mode::Pointer => {
            match name {
                "up" | "down" | "left" | "right" | "lb" | "rb" => haptic(false),
                "a" => haptic(true),
                _ => {}
            }
            state::emit_main("pad", serde_json::json!({ "b": name }))
        }
        Mode::Keyboard => {
            if name == "y" {
                crate::actions::close_keyboard();
            } else {
                state::emit_to("osk", "pad", serde_json::json!({ "b": name }));
            }
        }
        Mode::Media => media_key(name),
        _ => {}
    }
}

/// In the media player, buttons become the keys a player understands.
fn media_key(name: &str) {
    let vk = match name {
        "back" => return crate::actions::close_media(),
        "up" => inject::VK_UP,
        "down" => inject::VK_DOWN,
        "left" => inject::VK_LEFT,
        "right" => inject::VK_RIGHT,
        "a" => inject::VK_RETURN,
        "b" => inject::VK_ESCAPE,
        "x" => inject::VK_SPACE,
        "lb" => inject::VK_MEDIA_PREV,
        "rb" => inject::VK_MEDIA_NEXT,
        _ => return,
    };
    inject::key(vk);
}

/// A button pressed on the phone remote's Remote tab: acts as if a controller
/// pressed it. "menu" opens or hides the menu, like the combo. With the menu
/// hidden, directions, A and B become arrow keys, Enter and Esc for the app in front.
pub fn remote_press(name: &str) {
    const KNOWN: [&str; 9] = ["up", "down", "left", "right", "a", "b", "x", "y", "start"];
    if name == "menu" {
        crate::actions::toggle_menu();
        return;
    }
    let Some(name) = KNOWN.iter().copied().find(|k| *k == name) else { return };
    let mode = state::mode();
    match mode {
        Mode::Hidden => {
            let vk = match name {
                "up" => inject::VK_UP,
                "down" => inject::VK_DOWN,
                "left" => inject::VK_LEFT,
                "right" => inject::VK_RIGHT,
                "a" => inject::VK_RETURN,
                "b" => inject::VK_ESCAPE,
                "x" => inject::VK_SPACE,
                _ => return,
            };
            inject::key(vk);
        }
        Mode::Mouse => match name {
            "a" => {
                inject::mouse_button(true, true);
                inject::mouse_button(true, false);
            }
            "x" => {
                inject::mouse_button(false, true);
                inject::mouse_button(false, false);
            }
            "b" => crate::actions::show_menu(),
            "y" => crate::actions::open_keyboard(),
            _ => {}
        },
        _ => on_named(mode, name, true),
    }
}
