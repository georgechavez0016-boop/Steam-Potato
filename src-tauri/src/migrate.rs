//! Moving over from the old name. Up to preview 35 the app was "Steam Potato"
//! and kept its files in %APPDATA%\SteamPotato (settings) and
//! %LOCALAPPDATA%\SteamPotato (log, Discord sign-in, site icons). On the first
//! start under the new name, those folders move to ...\SteamedPotato so
//! settings, pins and the Discord sign-in carry over. Runs before anything
//! else touches either folder.

use std::path::{Path, PathBuf};

const OLD_DIR: &str = "SteamPotato";
const NEW_DIR: &str = "SteamedPotato";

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
