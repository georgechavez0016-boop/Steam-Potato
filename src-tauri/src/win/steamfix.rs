//! The Steam layout fix toggle, Windows side: close Steam, have
//! `crate::steamfix` write (or undo) the layout files, start Steam again and
//! check that it came back and is on screen.

use super::{apps, steam, wins};
use crate::steamfix::{self, Paths, Status};
use crate::{log, state};
use serde::Serialize;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;

/// How a fix or undo went, for the Settings page.
#[derive(Serialize, Default)]
pub struct Outcome {
    pub ok: bool,
    /// Steam was running and had to be restarted.
    pub restarted: bool,
    /// Steam is running again (or wasn't running to begin with).
    pub steam_running: bool,
    /// A Steam window is on screen.
    pub steam_visible: bool,
    pub message: String,
    pub status: Status,
}

/// The signed-in Steam account (its short id, as used in folder names).
fn account() -> Option<String> {
    unsafe {
        let mut v = 0u32;
        let mut len = 4u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(HSTRING::from("Software\\Valve\\Steam\\ActiveProcess").as_ptr()),
            PCWSTR(HSTRING::from("ActiveUser").as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut len),
        )
        .ok()
        .ok()?;
        (v != 0).then(|| v.to_string())
    }
}

/// Steam's folders for the signed-in account. When Steam isn't running there
/// is no signed-in account in the registry, so fall back to the only (or the
/// newest) account folder.
fn paths() -> Option<Paths> {
    let root = std::path::PathBuf::from(steam::steam_path()?);
    if let Some(acc) = account() {
        return Some(Paths::new(&root, &acc));
    }
    let dir = root.join("steamapps").join("common").join("Steam Controller Configs");
    let newest = std::fs::read_dir(&dir).ok()?.flatten().filter(|e| e.path().join("config").is_dir()).max_by_key(|e| {
        e.path().join("config").metadata().and_then(|m| m.modified()).ok()
    })?;
    Some(Paths::new(&root, &newest.file_name().to_string_lossy()))
}

pub fn status() -> Status {
    match paths() {
        Some(p) => steamfix::plan(&p).1,
        None => Status::default(),
    }
}

/// Process ids of running programs with this file name.
fn pids(exe: &str) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe) {
                out.push(e.th32ProcessID);
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

pub fn is_steam_running() -> bool {
    !pids("steam.exe").is_empty()
}

/// A Steam window (its main window or Big Picture) that is on screen.
fn steam_visible() -> bool {
    wins::list().iter().any(|w| {
        let exe = w.exe.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
        (exe == "steamwebhelper.exe" || exe == "steam.exe") && w.title.contains("Steam")
    })
}

fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    done()
}

/// Ask Steam to quit the normal way and wait for it to be gone.
fn close_steam(exe: &str, timeout: Duration, tag: &str) -> bool {
    log::line(&format!("{tag}: asking Steam to shut down"));
    apps::shell_open(exe, "-shutdown");
    let gone = wait_until(timeout, || !is_steam_running());
    log::line(&format!("{tag}: Steam closed = {gone}"));
    gone
}

/// Ask Steam to shut down cleanly and wait up to 12 s for it to exit.
pub fn quit_steam() -> bool {
    if !is_steam_running() {
        log::line("steam: already not running");
        return true;
    }
    let Some(root) = steam::steam_path() else {
        log::line("steam: install path not found");
        return false;
    };
    close_steam(&format!("{root}\\steam.exe"), Duration::from_secs(12), "steam")
}

/// Start Steam where it was (Big Picture if that was open) and check it's
/// running and on screen. One more nudge to show its window if it started
/// hidden in the tray.
fn start_steam(big_picture: bool, out: &mut Outcome) {
    let target = if big_picture { "steam://open/bigpicture" } else { "steam://open/main" };
    log::line(&format!("steam fix: starting Steam ({target})"));
    apps::shell_open(target, "");
    out.steam_running = wait_until(Duration::from_secs(60), is_steam_running);
    out.steam_visible = out.steam_running && wait_until(Duration::from_secs(45), steam_visible);
    if out.steam_running && !out.steam_visible {
        apps::shell_open(target, "");
        out.steam_visible = wait_until(Duration::from_secs(20), steam_visible);
    }
    log::line(&format!("steam fix: Steam running {}, on screen {}", out.steam_running, out.steam_visible));
}

/// Turn the fix on (`on`) or put the backup back, restarting Steam around it.
pub fn run(on: bool) -> Outcome {
    let mut out = Outcome::default();
    let (Some(p), Some(root)) = (paths(), steam::steam_path()) else {
        out.message = "Steam isn't installed for this Windows user.".into();
        return out;
    };
    let (plans, st) = steamfix::plan(&p);
    if on && plans.is_empty() {
        out.ok = st.applied;
        out.message = if st.applied { "Already set up.".into() } else { "No Steam Desktop Layout found to fix.".into() };
        out.status = st;
        return out;
    }
    let was_running = is_steam_running();
    let big_picture = state::big_picture();
    if was_running && !close_steam(&format!("{root}\\steam.exe"), Duration::from_secs(45), "steam fix") {
        out.message = "Steam didn't close, so nothing was changed. Close it yourself and try again.".into();
        out.steam_running = true;
        out.steam_visible = steam_visible();
        out.status = st;
        return out;
    }
    let result = if on { steamfix::write(&p, &plans) } else { steamfix::restore() };
    log::line(&format!("steam fix: {} -> {:?}", if on { "apply" } else { "undo" }, result));
    out.ok = result.is_ok();
    if was_running {
        out.restarted = true;
        start_steam(big_picture, &mut out);
    } else {
        out.steam_running = false;
    }
    out.message = match (&result, was_running) {
        (Err(e), _) => format!("Couldn't change Steam's files: {e}"),
        (Ok(_), false) => "Done. It takes effect when Steam starts.".into(),
        (Ok(_), true) if !out.steam_running => "Done, but Steam didn't start again. Open it from Home.".into(),
        (Ok(_), true) if !out.steam_visible => "Done. Steam restarted but its window isn't showing yet.".into(),
        (Ok(_), true) => "Done. Steam restarted and is back on screen.".into(),
    };
    out.status = steamfix::plan(&p).1;
    out
}
