//! Fake mouse and keyboard input with SendInput.
#![allow(dead_code)]

use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const VK_UP: u16 = 0x26;
pub const VK_DOWN: u16 = 0x28;
pub const VK_LEFT: u16 = 0x25;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_SPACE: u16 = 0x20;
pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_MEDIA_NEXT: u16 = 0xB0;
pub const VK_MEDIA_PREV: u16 = 0xB1;
pub const VK_MEDIA_PLAY_PAUSE: u16 = 0xB3;
pub const VK_VOLUME_MUTE: u16 = 0xAD;
pub const VK_VOLUME_DOWN: u16 = 0xAE;
pub const VK_VOLUME_UP: u16 = 0xAF;

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_input(vk: u16, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    // Arrow keys and friends are "extended" keys; without the flag some apps see numpad keys.
    if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

/// Press and release one key.
pub fn key(vk: u16) {
    send(&[key_input(vk, false), key_input(vk, true)]);
}

pub fn key_down(vk: u16) {
    send(&[key_input(vk, false)]);
}

pub fn key_up(vk: u16) {
    send(&[key_input(vk, true)]);
}

/// Press a shortcut such as Ctrl+Shift+M: modifiers down, key, modifiers up.
pub fn chord(mods: &[u16], vk: u16) {
    let mut v: Vec<INPUT> = mods.iter().map(|&m| key_input(m, false)).collect();
    v.push(key_input(vk, false));
    v.push(key_input(vk, true));
    v.extend(mods.iter().rev().map(|&m| key_input(m, true)));
    send(&v);
}

/// Type text as Unicode characters, whatever the keyboard layout.
pub fn type_text(text: &str) {
    let mut v = Vec::new();
    for unit in text.encode_utf16() {
        for up in [false, true] {
            let mut flags = KEYEVENTF_UNICODE;
            if up {
                flags |= KEYEVENTF_KEYUP;
            }
            v.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
            });
        }
    }
    send(&v);
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

pub fn mouse_move(dx: i32, dy: i32) {
    send(&[mouse(MOUSEEVENTF_MOVE, dx, dy, 0)]);
}

/// Scroll; 120 is one notch, positive scrolls up.
pub fn mouse_wheel(amount: i32) {
    send(&[mouse(MOUSEEVENTF_WHEEL, 0, 0, amount)]);
}

/// Scroll sideways; positive scrolls right.
pub fn mouse_hwheel(amount: i32) {
    send(&[mouse(MOUSEEVENTF_HWHEEL, 0, 0, amount)]);
}

/// Mouse buttons we have pressed and not yet let go: bit 0 left, bit 1 right.
static HELD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn mouse_button(left: bool, down: bool) {
    let bit = if left { 1 } else { 2 };
    if down {
        HELD.fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
    } else {
        HELD.fetch_and(!bit, std::sync::atomic::Ordering::Relaxed);
    }
    let f = match (left, down) {
        (true, true) => MOUSEEVENTF_LEFTDOWN,
        (true, false) => MOUSEEVENTF_LEFTUP,
        (false, true) => MOUSEEVENTF_RIGHTDOWN,
        (false, false) => MOUSEEVENTF_RIGHTUP,
    };
    send(&[mouse(f, 0, 0, 0)]);
}

/// Let go of any mouse button we are still holding. Called when the pad
/// stops driving the cursor, so a button held down as the mode changed
/// (A, then B for the menu) doesn't stay pressed in Windows.
pub fn release_mouse_buttons() {
    let held = HELD.swap(0, std::sync::atomic::Ordering::Relaxed);
    if held & 1 != 0 {
        send(&[mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)]);
    }
    if held & 2 != 0 {
        send(&[mouse(MOUSEEVENTF_RIGHTUP, 0, 0, 0)]);
    }
}

/// Move the cursor out of the way (bottom-right corner of the main screen),
/// so it doesn't sit over the menu once the pad goes back to focus navigation.
pub fn park_cursor() {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let _ = SetCursorPos(GetSystemMetrics(SM_CXSCREEN) - 1, GetSystemMetrics(SM_CYSCREEN) - 1);
    }
}

/// Put the cursor in the middle of the main screen.
pub fn center_cursor() {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let _ = SetCursorPos(GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN) / 2);
    }
}
