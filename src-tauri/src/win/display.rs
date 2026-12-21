//! Screens: list them, pick the main one, the Win+P modes (extend,
//! duplicate, one screen only) and HDR. Every layout change can be undone
//! by `revert`, which puts back the layout saved just before it.

use serde::Serialize;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID};
use windows::Win32::Graphics::Gdi::DISPLAYCONFIG_PATH_ACTIVE;

#[derive(Clone, Debug, Serialize)]
pub struct Screen {
    /// `adapterLow:adapterHigh:targetId`
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub connection: String,
    pub active: bool,
    pub primary: bool,
    pub hdr_supported: bool,
    pub hdr_on: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Layout {
    pub screens: Vec<Screen>,
    /// `extend`, `duplicate` or `single`
    pub mode: String,
}

/// A saved layout (the active paths and their modes).
#[derive(Clone)]
pub struct Snapshot {
    paths: Vec<DISPLAYCONFIG_PATH_INFO>,
    modes: Vec<DISPLAYCONFIG_MODE_INFO>,
}
unsafe impl Send for Snapshot {}

fn query(flags: QUERY_DISPLAY_CONFIG_FLAGS) -> Option<Snapshot> {
    unsafe {
        for _ in 0..3 {
            let (mut np, mut nm) = (0u32, 0u32);
            if GetDisplayConfigBufferSizes(flags, &mut np, &mut nm) != ERROR_SUCCESS {
                return None;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let r = QueryDisplayConfig(flags, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None);
            if r == ERROR_SUCCESS {
                paths.truncate(np as usize);
                modes.truncate(nm as usize);
                return Some(Snapshot { paths, modes });
            }
            // The layout changed between the two calls: try again.
        }
        None
    }
}

pub fn snapshot() -> Option<Snapshot> {
    query(QDC_ONLY_ACTIVE_PATHS)
}

fn apply(s: &Snapshot) -> bool {
    unsafe { SetDisplayConfig(Some(&s.paths), Some(&s.modes), SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_SAVE_TO_DATABASE | SDC_ALLOW_CHANGES) == 0 }
}

pub fn revert(s: &Snapshot) -> bool {
    apply(s)
}

fn id_of(adapter: LUID, target: u32) -> String {
    format!("{}:{}:{}", adapter.LowPart, adapter.HighPart, target)
}

fn target_name(adapter: LUID, target: u32) -> (String, DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) {
    unsafe {
        let mut n = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        n.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        n.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        n.header.adapterId = adapter;
        n.header.id = target;
        if DisplayConfigGetDeviceInfo(&mut n.header) != 0 {
            return (String::new(), DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY(-1));
        }
        let len = n.monitorFriendlyDeviceName.iter().position(|&c| c == 0).unwrap_or(64);
        (String::from_utf16_lossy(&n.monitorFriendlyDeviceName[..len]), n.outputTechnology)
    }
}

fn connection(t: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> &'static str {
    match t {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => "USB-C",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => "VGA",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => "Wireless",
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED => "Built-in",
        _ => "",
    }
}

// Windows 11 24H2 split HDR from wide colour and added these two calls;
// the crate doesn't have them yet, so they're laid out here (wingdi.h).
const GET_ADVANCED_COLOR_INFO_2: i32 = 15;
const SET_HDR_STATE: i32 = 16;

#[repr(C)]
#[derive(Default)]
struct AdvancedColorInfo2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    value: u32,
    color_encoding: i32,
    bits_per_color_channel: u32,
    active_color_mode: i32,
}

#[repr(C)]
#[derive(Default)]
struct SetHdrState {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    value: u32,
}

fn header(kind: i32, size: usize, adapter: LUID, target: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: size as u32, adapterId: adapter, id: target }
}

/// (supported, on)
fn hdr_state(adapter: LUID, target: u32) -> (bool, bool) {
    unsafe {
        // 24H2 and later: bit 4 HDR supported, bit 5 HDR switched on by the user.
        let mut c2 = AdvancedColorInfo2 { header: header(GET_ADVANCED_COLOR_INFO_2, std::mem::size_of::<AdvancedColorInfo2>(), adapter, target), ..Default::default() };
        if DisplayConfigGetDeviceInfo(&mut c2.header) == 0 {
            let v = c2.value;
            return (v & (1 << 4) != 0, v & (1 << 5) != 0);
        }
        // Older Windows: bit 0 supported, bit 1 on, bit 3 blocked by policy.
        let mut c = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
        c.header = header(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO.0, std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(), adapter, target);
        if DisplayConfigGetDeviceInfo(&mut c.header) != 0 {
            return (false, false);
        }
        let v = c.Anonymous.value;
        (v & 1 != 0 && v & 8 == 0, v & 2 != 0)
    }
}

/// Switch HDR and check that Windows really did it.
pub fn set_hdr(id: &str, on: bool) -> bool {
    let (adapter, target) = parse_id(id);
    let sent = unsafe {
        let mut s2 = SetHdrState { header: header(SET_HDR_STATE, std::mem::size_of::<SetHdrState>(), adapter, target), value: on as u32 };
        let r2 = DisplayConfigSetDeviceInfo(&mut s2.header);
        if r2 == 0 {
            true
        } else {
            let mut s = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE::default();
            s.header = header(DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE.0, std::mem::size_of::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>(), adapter, target);
            s.Anonymous.value = on as u32;
            let r = DisplayConfigSetDeviceInfo(&s.header);
            crate::log::line(&format!("set_hdr {id} {on}: new call {r2}, old call {r}"));
            r == 0
        }
    };
    // The screen takes a moment to switch.
    for _ in 0..15 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if hdr_state(adapter, target).1 == on {
            crate::log::line(&format!("set_hdr {id} {on}: done"));
            return true;
        }
    }
    crate::log::line(&format!("set_hdr {id} {on}: sent={sent} but state didn't change"));
    false
}

fn parse_id(id: &str) -> (LUID, u32) {
    let mut it = id.split(':');
    let low = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let high = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let t = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (LUID { LowPart: low, HighPart: high }, t)
}

fn source_pos(s: &Snapshot, p: &DISPLAYCONFIG_PATH_INFO) -> Option<(i32, i32, u32, u32)> {
    unsafe {
        let m = s.modes.get(p.sourceInfo.Anonymous.modeInfoIdx as usize)?;
        if m.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
            return None;
        }
        let sm = m.Anonymous.sourceMode;
        Some((sm.position.x, sm.position.y, sm.width, sm.height))
    }
}

/// Every connected screen, active or not, and the current mode.
pub fn layout() -> Layout {
    let active = snapshot();
    let mut screens: Vec<Screen> = Vec::new();
    let mut mode = "single".to_string();
    if let Some(a) = &active {
        let sources: std::collections::HashSet<(i32, u32, u32)> =
            a.paths.iter().map(|p| (p.sourceInfo.adapterId.HighPart, p.sourceInfo.adapterId.LowPart, p.sourceInfo.id)).collect();
        if a.paths.len() > 1 {
            mode = if sources.len() < a.paths.len() { "duplicate" } else { "extend" }.into();
        }
        for p in &a.paths {
            let t = &p.targetInfo;
            let id = id_of(t.adapterId, t.id);
            if screens.iter().any(|s| s.id == id) {
                continue;
            }
            let (name, tech) = target_name(t.adapterId, t.id);
            let (x, y, w, h) = source_pos(a, p).unwrap_or((1, 1, 0, 0));
            let hz = if t.refreshRate.Denominator > 0 { (t.refreshRate.Numerator as f64 / t.refreshRate.Denominator as f64).round() as u32 } else { 0 };
            let (hs, ho) = hdr_state(t.adapterId, t.id);
            screens.push(Screen { id, name, width: w, height: h, hz, connection: connection(tech).into(), active: true, primary: x == 0 && y == 0, hdr_supported: hs, hdr_on: ho });
        }
    }
    // Connected but switched off (for example "TV only" is in use).
    if let Some(all) = query(QDC_ALL_PATHS) {
        for p in &all.paths {
            let t = &p.targetInfo;
            if !t.targetAvailable.as_bool() {
                continue;
            }
            let id = id_of(t.adapterId, t.id);
            if screens.iter().any(|s| s.id == id) {
                continue;
            }
            let (name, tech) = target_name(t.adapterId, t.id);
            if name.is_empty() && tech.0 == -1 {
                continue;
            }
            screens.push(Screen { id, name, width: 0, height: 0, hz: 0, connection: connection(tech).into(), active: false, primary: false, hdr_supported: false, hdr_on: false });
        }
    }
    for (i, s) in screens.iter_mut().enumerate() {
        if s.name.is_empty() {
            s.name = if s.connection == "Built-in" { "Built-in screen".into() } else { format!("Screen {}", i + 1) };
        }
    }
    Layout { screens, mode }
}

fn extend_all() -> bool {
    unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND) == 0 }
}

pub fn set_mode(mode: &str) -> bool {
    match mode {
        "extend" => extend_all(),
        "duplicate" => unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_CLONE) == 0 },
        _ => false,
    }
}

/// Make this screen the main one (top-left at 0,0), turning it on if needed.
pub fn set_primary(id: &str) -> bool {
    let (adapter, target) = parse_id(id);
    let find = |s: &Snapshot| s.paths.iter().position(|p| p.targetInfo.adapterId == adapter && p.targetInfo.id == target);
    let mut s = match snapshot() {
        Some(s) => s,
        None => return false,
    };
    if find(&s).is_none() {
        if !extend_all() {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        s = match snapshot() {
            Some(s) => s,
            None => return false,
        };
    }
    let Some(i) = find(&s) else { return false };
    let Some((x0, y0, _, _)) = source_pos(&s, &s.paths[i]) else { return false };
    unsafe {
        for m in s.modes.iter_mut() {
            if m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
                m.Anonymous.sourceMode.position.x -= x0;
                m.Anonymous.sourceMode.position.y -= y0;
            }
        }
    }
    apply(&s)
}

/// Use only this screen; the others are switched off.
pub fn only(id: &str) -> bool {
    let (adapter, target) = parse_id(id);
    let find = |s: &Snapshot| s.paths.iter().position(|p| p.targetInfo.adapterId == adapter && p.targetInfo.id == target);
    let mut s = match snapshot() {
        Some(s) => s,
        None => return false,
    };
    if find(&s).is_none() || s.paths.len() > 1 && layout().mode == "duplicate" {
        if !extend_all() {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        s = match snapshot() {
            Some(s) => s,
            None => return false,
        };
    }
    let Some(i) = find(&s) else { return false };
    let mut p = s.paths[i];
    unsafe {
        let src = p.sourceInfo.Anonymous.modeInfoIdx as usize;
        let tgt = p.targetInfo.Anonymous.modeInfoIdx as usize;
        let mut modes = Vec::new();
        if let Some(m) = s.modes.get(src) {
            let mut m = *m;
            if m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
                m.Anonymous.sourceMode.position.x = 0;
                m.Anonymous.sourceMode.position.y = 0;
            }
            modes.push(m);
            p.sourceInfo.Anonymous.modeInfoIdx = 0;
        }
        if let Some(m) = s.modes.get(tgt) {
            modes.push(*m);
            p.targetInfo.Anonymous.modeInfoIdx = (modes.len() - 1) as u32;
        }
        p.flags |= DISPLAYCONFIG_PATH_ACTIVE;
        apply(&Snapshot { paths: vec![p], modes })
    }
}
