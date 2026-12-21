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
    /// Opens in Mouse mode (Home tiles; always false for Watch tiles).
    pub mouse: bool,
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
            Tile { name: p.name.clone(), target: p.target.clone(), icon: ic.png, tint: ic.tint, mouse: p.opens_in_mouse() }
        })
        .collect()
}

/// An app the user can pin, for the "Pin an app" picker.
#[derive(Clone, Debug, Serialize)]
pub struct Pickable {
    pub name: String,
    /// A Start-menu AppID, or `builtin:N` for one of Steamed Potato's own default pins.
    pub id: String,
    pub pinned: bool,
}

/// Start-menu entries that aren't apps someone would pin.
fn is_clutter(name: &str, id: &str) -> bool {
    let n = name.to_lowercase();
    id.starts_with("http") || ["uninstall", "readme", "read me", "release notes", "documentation", "help", "website"].iter().any(|w| n.contains(w))
}

/// Everything that can be pinned: our own defaults that were unpinned, then
/// Start-menu apps A to Z, each marked if it is pinned already.
pub fn pickable(pins: &[Pin]) -> Vec<Pickable> {
    let pinned = |target: &str| pins.iter().any(|p| p.target.eq_ignore_ascii_case(target));
    let mut out: Vec<Pickable> = crate::config::Config::default()
        .pins
        .iter()
        .enumerate()
        .filter(|(_, p)| !pinned(&p.target))
        .map(|(i, p)| Pickable { name: p.name.clone(), id: format!("builtin:{i}"), pinned: false })
        .collect();
    let mut apps: Vec<Pickable> = START_APPS
        .get_or_init(read_start_apps)
        .iter()
        .filter(|(n, id)| !n.is_empty() && !is_clutter(n, id))
        .map(|(n, id)| Pickable { name: n.clone(), id: id.clone(), pinned: pinned(&app_target(id)) })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.id == b.id);
    out.extend(apps);
    out
}

fn app_target(id: &str) -> String {
    format!("shell:AppsFolder\\{id}")
}

/// A small icon for a picker entry.
pub fn pickable_icon(id: &str) -> icons::Icon {
    if let Some(i) = id.strip_prefix("builtin:").and_then(|i| i.parse::<usize>().ok()) {
        let defaults = crate::config::Config::default().pins;
        return defaults.get(i).and_then(icon_source).map(|s| icons::uncached(&s, 96)).unwrap_or_default();
    }
    icons::uncached(&app_target(id), 96)
}

/// The pin for a picker entry, if the entry exists.
pub fn pin_for(id: &str) -> Option<Pin> {
    if let Some(i) = id.strip_prefix("builtin:").and_then(|i| i.parse::<usize>().ok()) {
        return crate::config::Config::default().pins.get(i).cloned();
    }
    let apps = START_APPS.get_or_init(read_start_apps);
    let (name, _) = apps.iter().find(|(_, a)| a == id)?;
    Some(Pin { name: name.clone(), target: app_target(id), ..Default::default() })
}

pub fn service_tiles(services: &[Service]) -> Vec<Tile> {
    services
        .iter()
        .map(|s| {
            // An installed app's own icon first, then the site's published logo.
            let ic = find_app(&s.app).map(|id| icons::for_path(&format!("shell:AppsFolder\\{id}"))).unwrap_or_default();
            if !ic.png.is_empty() {
                return Tile { name: s.name.clone(), target: s.url.clone(), icon: ic.png, tint: ic.tint, mouse: false };
            }
            let logo = super::siteicon::origin(&s.url).and_then(|o| {
                let hit = super::siteicon::cached(&o);
                if hit.is_none() {
                    // Fetch in the background; the Watch tab reloads when it lands.
                    super::siteicon::fetch_later(o, || crate::state::emit_main("services-changed", serde_json::json!({})));
                }
                hit
            });
            Tile { name: s.name.clone(), target: s.url.clone(), icon: logo.unwrap_or_default(), tint: s.tint.clone(), mouse: false }
        })
        .collect()
}

fn is_http_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn msedge_path() -> std::path::PathBuf {
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(var) {
            let p = std::path::Path::new(&base).join("Microsoft").join("Edge").join("Application").join("msedge.exe");
            if p.exists() {
                return p;
            }
        }
    }
    std::path::PathBuf::from("msedge")
}

/// Open a streaming service: its own app if installed, otherwise a
/// full-screen Edge app window (Edge plays protected video reliably).
pub fn open_service(s: &Service) -> bool {
    if let Some(id) = find_app(&s.app) {
        return shell_open(&format!("shell:AppsFolder\\{id}"), "");
    }
    if !is_http_url(&s.url) {
        return false;
    }
    let launched = std::process::Command::new(msedge_path())
        .arg(format!("--app={}", s.url))
        .arg("--start-fullscreen")
        .spawn()
        .is_ok();
    launched || shell_open(&s.url, "")
}
