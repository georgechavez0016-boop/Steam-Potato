//! Controller input through SDL3.
//!
//! One background thread owns SDL. It reads every connected gamepad (Xbox,
//! PlayStation, Switch, generic and the 2026 Steam Controller, including its
//! trackpads), watches for the menu combo, and turns presses into either menu
//! navigation events, mouse movement, or key presses, depending on the mode.

use crate::state::{self, Mode};
use crate::win::inject;
use serde::Serialize;
use std::collections::HashMap;
use std::ffi::CStr;
use std::time::{Duration, Instant};

use sdl3_sys::events::*;
use sdl3_sys::gamepad::*;
use sdl3_sys::hints::*;
use sdl3_sys::init::*;
use sdl3_sys::joystick::*;
use sdl3_sys::hidapi::*;
use sdl3_sys::power::*;
use std::sync::atomic::{AtomicU8, Ordering};

/// A haptic click waiting to be played: 0 none, 1 tick, 2 click.
static HAPTIC: AtomicU8 = AtomicU8::new(0);

/// Ask for a small click on Steam Controllers (played on the controller thread).
pub fn haptic(strong: bool) {
    if state::config().haptics {
        HAPTIC.store(if strong { 2 } else { 1 }, Ordering::Relaxed);
    }
}

/// Buttons by SDL's positional numbering (south = bottom face button).
const NAMES: [&str; 22] = [
    "a", "b", "x", "y", "back", "guide", "start", "ls", "rs", "lb", "rb", "up", "down", "left",
    "right", "misc1", "paddle1", "paddle2", "paddle3", "paddle4", "padclick", "misc2",
];

fn button_index(name: &str) -> Option<usize> {
    NAMES.iter().position(|n| *n == name)
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PadInfo {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub player: u32,
    /// 0-100, or -1 when unknown.
    pub battery: i32,
    pub charging: bool,
    pub wired: bool,
}

struct Pad {
    ptr: *mut SDL_Gamepad,
    info: PadInfo,
    down: [bool; 32],
    down_at: [Option<Instant>; 32],
    axes: [i16; 6],
    triggers: [bool; 2],
    /// Finger state per trackpad: (down, x, y).
    touch: [(bool, f32, f32); 2],
    low_warned: bool,
    /// Raw HID handle for haptic commands (2026 Steam Controller only).
    hid: *mut SDL_hid_device,
}

/// Play a click through Valve's haptic command report (0x82: side, kind, gain).
/// Side 2 = both pads; kind 1 = tick, 2 = click.
unsafe fn play_haptic(p: &Pad, kind: u8, gain: i8) {
    if !p.hid.is_null() {
        let buf = [0x82u8, 2, kind, gain as u8];
        SDL_hid_write(p.hid, buf.as_ptr(), buf.len());
    }
}

#[derive(Default)]
struct Repeat {
    dir: Option<&'static str>,
    next: Option<Instant>,
}

pub fn spawn() {
    std::thread::Builder::new()
        .name("controllers".into())
        .spawn(|| unsafe { run() })
        .expect("controller thread");
}

unsafe fn cstr(p: *const std::ffi::c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

unsafe fn kind_of(gp: *mut SDL_Gamepad, name: &str) -> &'static str {
    let t = SDL_GetGamepadType(gp);
    let lower = name.to_lowercase();
    if t == SDL_GAMEPAD_TYPE_STEAM || lower.contains("steam controller") {
        "steam"
    } else if t == SDL_GAMEPAD_TYPE_XBOX360 || t == SDL_GAMEPAD_TYPE_XBOXONE {
        "xbox"
    } else if t == SDL_GAMEPAD_TYPE_PS3 || t == SDL_GAMEPAD_TYPE_PS4 || t == SDL_GAMEPAD_TYPE_PS5 {
        "playstation"
    } else if t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO
        || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_LEFT
        || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT
        || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_PAIR
    {
        "switch"
    } else {
        "generic"
    }
}

unsafe fn read_power(pad: &mut Pad) -> bool {
    let mut pct: std::ffi::c_int = -1;
    let st = SDL_GetGamepadPowerInfo(pad.ptr, &mut pct);
    let conn = SDL_GetGamepadConnectionState(pad.ptr);
    // A wireless dongle (like the Steam Controller's puck) is a USB device, so SDL can
    // call it wired. Trust the battery instead: a pad running on its battery is wireless.
    let on_battery = st == SDL_POWERSTATE_ON_BATTERY || (pct >= 0 && st != SDL_POWERSTATE_NO_BATTERY && st != SDL_POWERSTATE_UNKNOWN);
    let wired = st == SDL_POWERSTATE_NO_BATTERY || (conn == SDL_JOYSTICK_CONNECTION_WIRED && !on_battery);
    let charging = st == SDL_POWERSTATE_CHARGING || st == SDL_POWERSTATE_CHARGED;
    let battery = if st == SDL_POWERSTATE_NO_BATTERY { -1 } else { pct };
    let changed = pad.info.battery != battery || pad.info.charging != charging || pad.info.wired != wired;
    pad.info.battery = battery;
    pad.info.charging = charging;
    pad.info.wired = wired;
    changed
}

fn publish(pads: &HashMap<u32, Pad>) {
    let mut list: Vec<PadInfo> = pads.values().map(|p| p.info.clone()).collect();
    list.sort_by_key(|p| p.player);
    state::set_controllers(list);
}

/// Everything the controller thread remembers between passes.
struct Ctl {
    pads: HashMap<u32, Pad>,
    next_player: u32,
    repeat: Repeat,
    combo_fired: bool,
    combo_since: Option<Instant>,
    last_power: Instant,
    last_hold_emit: Instant,
    scroll_acc: f32,
    /// Sideways scroll from the right stick, for rows of shows.
    hscroll_acc: f32,
    move_acc: (f32, f32),
    /// Kind of the pad that last pressed a button, for the on-screen glyphs.
    last_kind: String,
}

/// What one pass of the loop works with: the mode, the settings and the combo buttons.
struct Pass {
    mode: Mode,
    cfg: crate::config::Config,
    combo: Vec<usize>,
}

unsafe fn run() {
    SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
    SDL_SetHint(SDL_HINT_JOYSTICK_HIDAPI_STEAM, c"1".as_ptr());
    if !SDL_Init(SDL_INIT_GAMEPAD) {
        eprintln!("SDL_Init failed: {}", cstr(sdl3_sys::error::SDL_GetError()));
        return;
    }
    let mut c = Ctl {
        pads: HashMap::new(),
        next_player: 1,
        repeat: Repeat::default(),
        combo_fired: false,
        combo_since: None,
        last_power: Instant::now(),
        last_hold_emit: Instant::now(),
        scroll_acc: 0.0,
        hscroll_acc: 0.0,
        move_acc: (0.0, 0.0),
        last_kind: String::new(),
    };
    loop {
        let cfg = state::config();
        let combo = cfg.combo.iter().filter_map(|n| button_index(n)).collect();
        let pass = Pass { mode: state::mode(), cfg, combo };
        c.events(&pass);
        c.combo(&pass);
        c.repeat(&pass);
        c.hold(&pass);
        c.pointer(&pass);
        c.battery(&pass);
        c.haptics(&pass);
        // Poll fast while the user is driving something, slowly while hidden.
        let sleep = if pass.mode == Mode::Hidden { 16 } else { 8 };
        std::thread::sleep(Duration::from_millis(sleep));
    }
}

impl Ctl {
    /// 1. Drain SDL's event queue.
    unsafe fn events(&mut self, pass: &Pass) {
        let mut ev: SDL_Event = std::mem::zeroed();
        while SDL_PollEvent(&mut ev) {
            let ty = SDL_EventType(ev.r#type as _);
            if ty == SDL_EVENT_GAMEPAD_ADDED {
                self.added(ev.gdevice.which.0);
            } else if ty == SDL_EVENT_GAMEPAD_REMOVED {
                self.removed(ev.gdevice.which.0);
            } else if ty == SDL_EVENT_GAMEPAD_BUTTON_DOWN || ty == SDL_EVENT_GAMEPAD_BUTTON_UP {
                self.button(pass, ev.gbutton.which.0, ev.gbutton.button as usize, ev.gbutton.down);
            } else if ty == SDL_EVENT_GAMEPAD_AXIS_MOTION {
                self.axis(pass.mode, ev.gaxis.which.0, ev.gaxis.axis as usize, ev.gaxis.value);
            } else if ty == SDL_EVENT_GAMEPAD_TOUCHPAD_DOWN
                || ty == SDL_EVENT_GAMEPAD_TOUCHPAD_MOTION
                || ty == SDL_EVENT_GAMEPAD_TOUCHPAD_UP
            {
                self.touch(pass.mode, &ev.gtouchpad, ty != SDL_EVENT_GAMEPAD_TOUCHPAD_UP);
            }
        }
    }

    unsafe fn added(&mut self, which: u32) {
        if self.pads.contains_key(&which) {
            return;
        }
        let gp = SDL_OpenGamepad(SDL_JoystickID(which));
        if gp.is_null() {
            return;
        }
        let name = cstr(SDL_GetGamepadName(gp));
        if name.to_lowercase().contains("steam virtual gamepad") {
            // Steam's stand-in for a pad Steam has taken over; the real pad is already listed.
            SDL_CloseGamepad(gp);
            return;
        }
        let player = self.next_player;
        self.next_player += 1;
        let mut pad = Pad {
            ptr: gp,
            info: PadInfo { id: which, kind: kind_of(gp, &name).into(), name, player, battery: -1, charging: false, wired: false },
            down: [false; 32],
            down_at: [None; 32],
            axes: [0; 6],
            triggers: [false; 2],
            touch: [(false, 0.0, 0.0); 2],
            low_warned: false,
            hid: std::ptr::null_mut(),
        };
        if pad.info.kind == "steam" {
            let path = SDL_GetGamepadPath(gp);
            if !path.is_null() {
                pad.hid = SDL_hid_open_path(path);
            }
        }
        SDL_SetGamepadPlayerIndex(gp, (player - 1) as i32);
        read_power(&mut pad);
        self.pads.insert(which, pad);
        publish(&self.pads);
    }

    unsafe fn removed(&mut self, which: u32) {
        if let Some(p) = self.pads.remove(&which) {
            if !p.hid.is_null() {
                SDL_hid_close(p.hid);
            }
            SDL_CloseGamepad(p.ptr);
        }
        // Renumber players so the capsules stay 1, 2, 3...
        let mut ids: Vec<(u32, u32)> = self.pads.values().map(|p| (p.info.player, p.info.id)).collect();
        ids.sort();
        for (i, (_, id)) in ids.iter().enumerate() {
            if let Some(p) = self.pads.get_mut(id) {
                p.info.player = i as u32 + 1;
                // Keep the pad's player light in step with the number on screen.
                SDL_SetGamepadPlayerIndex(p.ptr, i as i32);
            }
        }
        self.next_player = self.pads.len() as u32 + 1;
        publish(&self.pads);
    }

    unsafe fn button(&mut self, pass: &Pass, which: u32, b: usize, down: bool) {
        let Some(p) = self.pads.get_mut(&which) else { return };
        if b >= 32 {
            return;
        }
        if down && p.info.kind != self.last_kind {
            self.last_kind = p.info.kind.clone();
            state::emit_main("pad-kind", serde_json::json!({ "kind": self.last_kind }));
        }
        let held_ms = p.down_at[b].map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
        p.down[b] = down;
        p.down_at[b] = if down { Some(Instant::now()) } else { None };
        let in_combo = pass.combo.contains(&b);
        if !(in_combo && (self.combo_fired || pass.mode == Mode::Hidden)) {
            on_button(pass.mode, b, down, held_ms, in_combo, &pass.combo, p);
        }
    }

    fn axis(&mut self, mode: Mode, which: u32, a: usize, value: i16) {
        let Some(p) = self.pads.get_mut(&which) else { return };
        if a < 6 {
            p.axes[a] = value;
        }
        if a >= 4 {
            let t = a - 4;
            let pressed = value > 16000;
            if pressed != p.triggers[t] {
                p.triggers[t] = pressed;
                if pressed {
                    on_named(mode, if t == 0 { "lt" } else { "rt" }, true);
                }
            }
        }
    }

    fn touch(&mut self, mode: Mode, t: &SDL_GamepadTouchpadEvent, now: bool) {
        if t.finger != 0 {
            return;
        }
        let Some(p) = self.pads.get_mut(&t.which.0) else { return };
        // PlayStation pads have one touchpad: treat it as the "right" (pointer) pad.
        let idx = if t.touchpad == 1 || p.info.kind == "playstation" { 1 } else { 0 };
        let (was, px, py) = p.touch[idx];
        // In the on-screen keyboard the right pad points at keys: where the thumb is
        // on the pad is where the focus goes on the key grid.
        if now && idx == 1 && mode == Mode::Keyboard {
            state::emit_to("osk", "point", serde_json::json!({ "x": t.x, "y": t.y }));
        }
        if was && now && mode.uses_pointer() {
            let (dx, dy) = (t.x - px, t.y - py);
            if idx == 1 {
                self.move_acc.0 += dx * 1600.0;
                self.move_acc.1 += dy * 1000.0;
            } else {
                self.scroll_acc -= dy * 1400.0;
            }
        }
        p.touch[idx] = (now, t.x, t.y);
    }

    /// 2. The menu combo: every combo button held on one pad.
    fn combo(&mut self, pass: &Pass) {
        let combo = &pass.combo;
        let combo_now = !combo.is_empty() && self.pads.values().any(|p| combo.iter().all(|&b| p.down[b]));
        if combo_now {
            let since = *self.combo_since.get_or_insert_with(Instant::now);
            if !self.combo_fired && since.elapsed() >= Duration::from_millis(pass.cfg.combo_hold_ms) {
                self.combo_fired = true;
                crate::actions::toggle_menu();
            }
        } else {
            self.combo_since = None;
            let any_combo_down = self.pads.values().any(|p| combo.iter().any(|&b| p.down[b]));
            if !any_combo_down {
                self.combo_fired = false;
            }
        }
    }

    /// 3. Directional repeat from the d-pad or left stick, for menu, keyboard and media.
    fn repeat(&mut self, pass: &Pass) {
        if !matches!(pass.mode, Mode::Menu | Mode::Keyboard | Mode::Media) {
            self.repeat = Repeat::default();
            return;
        }
        let dir = self.pads.values().find_map(direction);
        match (dir, self.repeat.dir) {
            (Some(d), Some(prev)) if d == prev => {
                if self.repeat.next.map_or(false, |t| Instant::now() >= t) {
                    on_named(pass.mode, d, true);
                    self.repeat.next = Some(Instant::now() + Duration::from_millis(90));
                }
            }
            (Some(d), _) => {
                on_named(pass.mode, d, true);
                self.repeat = Repeat { dir: Some(d), next: Some(Instant::now() + Duration::from_millis(380)) };
            }
            (None, _) => self.repeat = Repeat::default(),
        }
    }

    /// 4. Hold progress for hold-to-confirm buttons (A and Y).
    fn hold(&mut self, pass: &Pass) {
        if !matches!(pass.mode, Mode::Menu | Mode::Pointer) || self.last_hold_emit.elapsed() < Duration::from_millis(80) {
            return;
        }
        self.last_hold_emit = Instant::now();
        for b in [0usize, 3] {
            let held = self.pads.values().filter_map(|p| p.down_at[b]).map(|t| t.elapsed().as_millis() as u64).max();
            if let Some(ms) = held.filter(|ms| *ms > 150) {
                state::emit_main("pad-hold", serde_json::json!({ "b": NAMES[b], "ms": ms }));
            }
        }
    }

    /// 5. Pointer movement and scrolling.
    fn pointer(&mut self, pass: &Pass) {
        if !pass.mode.uses_pointer() {
            self.move_acc = (0.0, 0.0);
            self.scroll_acc = 0.0;
            self.hscroll_acc = 0.0;
            return;
        }
        let speed = pass.cfg.mouse_speed;
        for p in self.pads.values() {
            // Left stick moves the pointer.
            if let Some((x, y, scale)) = stick(p, 0, 1) {
                self.move_acc.0 += x * scale * speed;
                self.move_acc.1 += y * scale * speed;
            }
            // Right stick scrolls, when pushed mostly up or down.
            if let Some((x, y, scale)) = stick(p, 2, 3) {
                if y.abs() > x.abs() {
                    self.scroll_acc -= y * scale * 9.0;
                } else {
                    self.hscroll_acc += x * scale * 9.0;
                }
            }
        }
        let (mx, my) = (self.move_acc.0.trunc() as i32, self.move_acc.1.trunc() as i32);
        if mx != 0 || my != 0 {
            inject::mouse_move(mx, my);
            self.move_acc.0 -= mx as f32;
            self.move_acc.1 -= my as f32;
        }
        if self.scroll_acc.abs() >= 12.0 {
            let w = (self.scroll_acc / 12.0).trunc() as i32;
            inject::mouse_wheel(w * 12);
            self.scroll_acc -= (w * 12) as f32;
        }
        if self.hscroll_acc.abs() >= 12.0 {
            let w = (self.hscroll_acc / 12.0).trunc() as i32;
            inject::mouse_hwheel(w * 12);
            self.hscroll_acc -= (w * 12) as f32;
        }
    }

    /// 6. Battery, every 5 seconds.
    unsafe fn battery(&mut self, pass: &Pass) {
        if self.last_power.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.last_power = Instant::now();
        let limit = pass.cfg.low_battery_percent;
        let mut changed = false;
        for p in self.pads.values_mut() {
            changed |= read_power(p);
            let i = &p.info;
            let low = i.battery >= 0 && !i.charging && !i.wired && i.battery < limit;
            if low && !p.low_warned {
                p.low_warned = true;
                crate::actions::low_battery(&p.info);
            } else if !low && (i.charging || i.battery > limit + 5) {
                p.low_warned = false;
            }
        }
        if changed {
            publish(&self.pads);
        }
    }

    /// 7. Haptic clicks requested since the last pass.
    unsafe fn haptics(&self, pass: &Pass) {
        let h = HAPTIC.swap(0, Ordering::Relaxed);
        if h != 0 {
            for p in self.pads.values() {
                play_haptic(p, h, pass.cfg.haptic_gain);
            }
        }
    }
}

/// The direction a pad's d-pad or left stick points, if any.
fn direction(p: &Pad) -> Option<&'static str> {
    let lx = p.axes[0] as f32 / 32767.0;
    let ly = p.axes[1] as f32 / 32767.0;
    if p.down[11] || ly < -0.6 {
        Some("up")
    } else if p.down[12] || ly > 0.6 {
        Some("down")
    } else if p.down[13] || lx < -0.6 {
        Some("left")
    } else if p.down[14] || lx > 0.6 {
        Some("right")
    } else {
        None
    }
}

/// A stick's position past the dead zone: (x, y, curve scale), or None inside it.
fn stick(p: &Pad, ax: usize, ay: usize) -> Option<(f32, f32, f32)> {
    let x = p.axes[ax] as f32 / 32767.0;
    let y = p.axes[ay] as f32 / 32767.0;
    let mag = (x * x + y * y).sqrt();
    (mag > 0.18).then(|| (x, y, ((mag - 0.18) / 0.82).powi(2) / mag))
}

/// A button went down or up on a pad.
unsafe fn on_button(mode: Mode, b: usize, down: bool, held_ms: u64, in_combo: bool, combo: &[usize], p: &Pad) {
    let name = NAMES.get(b).copied().unwrap_or("other");
    // Pressing a trackpad down always gets a click under the thumb, in every mode but Hidden.
    if down && mode != Mode::Hidden && matches!(name, "padclick" | "misc2") && p.info.kind == "steam" {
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
                _ if !desktop => forward(mode, name, down, held_ms, in_combo, combo, p),
                _ => {}
            }
        }
        _ => forward(mode, name, down, held_ms, in_combo, combo, p),
    }
}

/// Send a press to the menu, the keyboard, or the media player as keys.
fn forward(mode: Mode, name: &'static str, down: bool, held_ms: u64, in_combo: bool, combo: &[usize], p: &Pad) {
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
        let others_down = combo.iter().any(|&c| p.down[c]);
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

fn on_named(mode: Mode, name: &'static str, _down: bool) {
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
