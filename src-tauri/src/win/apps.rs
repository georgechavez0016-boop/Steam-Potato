//! Launching things: pinned apps, URLs, Start-menu apps, and streaming
//! services in their own app or a full-screen browser window.

use super::icons;
use crate::config::{Pin, Service};
use serde::Serialize;
use std::sync::OnceLock;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Debug, Serialize)]
pub struct Tile {
    pub name: String,
    pub target: String,
    pub icon: String,
    pub tint: String,
}

/// Start-menu apps (name, AppUserModelID), read once in the background.
static START_APPS: OnceLock<Vec<(String, String)>> = OnceLock::new();

pub fn warm_up() {
    std::thread::spawn(|| {
        let _ = START_APPS.get_or_init(read_start_apps);
    });
}

fn read_start_apps() -> Vec<(String, String)> {
    let out = super::power::run_quiet(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", "Get-StartApps | ForEach-Object { $_.Name + \"`t\" + $_.AppID }"],
    );
    out.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(n, id)| (n.trim().to_string(), id.trim().to_string()))
        .collect()
}

/// The AppID of an installed Start-menu app with this exact name.
pub fn find_app(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let apps = START_APPS.get_or_init(read_start_apps);
    apps.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, id)| id.clone())
}

/// Open a file, program, URL or `shell:` path the way Explorer would.
pub fn shell_open(target: &str, args: &str) -> bool {
    unsafe {
        let t = HSTRING::from(target);
        let a = HSTRING::from(args);
        let r = ShellExecuteW(None, &HSTRING::from("open"), &t, if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) }, PCWSTR::null(), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}

/// The program that opens web links.
fn default_browser_exe() -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &HSTRING::from("http"), &HSTRING::from("open"), Some(PWSTR(buf.as_mut_ptr())), &mut len).ok().ok()?;
        Some(String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]))
    }
}

fn discord_icon_path() -> Option<String> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let p = std::path::Path::new(&local).join("Discord").join("app.ico");
    p.exists().then(|| p.to_string_lossy().into_owned())
}

/// Where to read a pin's icon from.
fn icon_source(pin: &Pin) -> Option<String> {
    match pin.icon.as_str() {
        "steam" => super::steam::steam_path().map(|p| format!("{p}\\steam.exe")),
        "browser" => default_browser_exe(),
        "discord" => discord_icon_path(),
        "" => Some(pin.target.clone()),
        other => Some(other.to_string()),
    }
}

pub fn pin_tiles(pins: &[Pin]) -> Vec<Tile> {
    pins.iter()
        .map(|p| {
            let ic = icon_source(p).map(|s| icons::for_path(&s)).unwrap_or_default();
            Tile { name: p.name.clone(), target: p.target.clone(), icon: ic.png, tint: ic.tint }
        })
        .collect()
}

pub fn service_tiles(services: &[Service]) -> Vec<Tile> {
    services
        .iter()
        .map(|s| {
            // An installed app's own icon first, then the site's published logo.
            let ic = find_app(&s.app).map(|id| icons::for_path(&format!("shell:AppsFolder\\{id}"))).unwrap_or_default();
            if !ic.png.is_empty() {
                return Tile { name: s.name.clone(), target: s.url.clone(), icon: ic.png, tint: ic.tint };
            }
            let logo = super::siteicon::origin(&s.url).and_then(|o| {
                let hit = super::siteicon::cached(&o);
                if hit.is_none() {
                    // Fetch in the background; the Watch tab reloads when it lands.
                    super::siteicon::fetch_later(o, || crate::state::emit_main("services-changed", serde_json::json!({})));
                }
                hit
            });
            Tile { name: s.name.clone(), target: s.url.clone(), icon: logo.unwrap_or_default(), tint: s.tint.clone() }
        })
        .collect()
}

/// Open a streaming service: its own app if installed, otherwise a
/// full-screen Edge app window (Edge plays protected video reliably).
pub fn open_service(s: &Service) -> bool {
    if let Some(id) = find_app(&s.app) {
        return shell_open(&format!("shell:AppsFolder\\{id}"), "");
    }
    shell_open("msedge", &format!("--app={} --start-fullscreen", s.url)) || shell_open(&s.url, "")
}
