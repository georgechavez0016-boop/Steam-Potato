//! Moving over from the old name. Up to preview 36 the app was "Steam Potato"
//! and kept its files in %APPDATA%\SteamPotato (settings) and
//! %LOCALAPPDATA%\SteamPotato (log, Discord sign-in, site icons). On the first
//! start under the new name, those folders move to ...\SteamedPotato so
//! settings, pins and the Discord sign-in carry over. Runs before anything
//! else touches either folder. It also removes the old-named startup entries
//! (the sign-in task that early previews made, and the "Steam Potato" Run value);
//! the app now starts only through its own Run value.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const OLD_DIR: &str = "SteamPotato";
const NEW_DIR: &str = "SteamedPotato";

// Startup entries this app made before the rename (preview 36 and earlier).
const OLD_TASK_NAME: &str = "Steam Potato menu at sign-in";
const OLD_RUN_VALUE: &str = "Steam Potato";
// The preview zips shipped it as "Steam Potato.exe"; a cargo build names it steam-potato.exe.
const OLD_EXES: [&str; 2] = ["steam potato.exe", "steam-potato.exe"];
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn carry_over_old_folders() {
    let mut notes = Vec::new();
    for var in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from) else { continue };
        if let Some(note) = move_folder(&base.join(OLD_DIR), &base.join(NEW_DIR)) {
            notes.push(format!("{var}: {note}"));
        }
    }
    // The log was steam-potato.log; keep its history under the new file name.
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let dir = local.join(NEW_DIR);
        let (old, new) = (dir.join("steam-potato.log"), dir.join("steamed-potato.log"));
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(&old, &new);
        }
    }
    for n in notes {
        crate::log::line(&format!("rename: {n}"));
    }
}

/// Moves `old` to `new` if `new` doesn't exist yet. A plain rename fails when
/// the old app is still running and holds files open; then copy what can be
/// read and leave the old folder for the old app.
fn move_folder(old: &Path, new: &Path) -> Option<String> {
    if !old.is_dir() || new.exists() {
        return None;
    }
    match std::fs::rename(old, new) {
        Ok(()) => Some("moved the old folder".into()),
        Err(e) => {
            let skipped = copy_tree(old, new);
            Some(format!("rename failed ({e}); copied instead, {skipped} file(s) skipped"))
        }
    }
}

/// Copies a folder tree, returning how many files couldn't be copied.
fn copy_tree(from: &Path, to: &Path) -> usize {
    if std::fs::create_dir_all(to).is_err() {
        return 1;
    }
    let Ok(entries) = std::fs::read_dir(from) else { return 1 };
    let mut skipped = 0;
    for entry in entries.flatten() {
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        match entry.file_type() {
            Ok(t) if t.is_dir() => skipped += copy_tree(&src, &dst),
            Ok(t) if t.is_file() => {
                if std::fs::copy(&src, &dst).is_err() {
                    skipped += 1;
                }
            }
            _ => {}
        }
    }
    skipped
}

/// Removes the sign-in task and Run value that this app made under its old
/// name, but only when they start our old exe ("Steam Potato.exe" or steam-potato.exe). The
/// separate "Steam Potato Launcher" app and its entries are never touched.
pub fn remove_old_name_entries() {
    if let Some(xml) = run_quiet("schtasks", &["/Query", "/TN", OLD_TASK_NAME, "/XML"]) {
        if starts_old_exe(&xml) && run_quiet("schtasks", &["/Delete", "/TN", OLD_TASK_NAME, "/F"]).is_some() {
            crate::log::line("rename: removed the old sign-in task");
        }
    }
    if let Some(out) = run_quiet("reg", &["query", RUN_KEY, "/v", OLD_RUN_VALUE]) {
        if starts_old_exe(&out) && run_quiet("reg", &["delete", RUN_KEY, "/v", OLD_RUN_VALUE, "/f"]).is_some() {
            crate::log::line("rename: removed the old Run value");
        }
    }
}

/// True if the text names our old exe as a whole file name (after a backslash),
/// so "Steam Potato Launcher.exe" or "my-steam-potato.exe" don't count.
fn starts_old_exe(text: &str) -> bool {
    let lower = text.replace('\0', "").to_lowercase();
    OLD_EXES.iter().any(|exe| lower.contains(&format!("\\{exe}")))
}

/// Runs a console tool with no window; Some(stdout) if it succeeded.
fn run_quiet(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
