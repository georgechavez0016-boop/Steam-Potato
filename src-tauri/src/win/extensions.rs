//! Browser extensions for the YouTube view: uBlock Origin, copied from the
//! user's own Edge (or Chrome) profile, since WebView2 loads only unpacked
//! extensions from a folder.

use std::fs;
use std::path::{Path, PathBuf};

/// uBlock Origin's ids in the Edge Add-ons and Chrome Web Store.
const UBLOCK_IDS: [&str; 2] = ["odfafepnkmbhccpbejgmiehpchacaeak", "cjpalhdlnbpafiamejdnhcphjbkeiagm"];

/// Fills `dir` with uBlock Origin if the user has it installed, refreshing the
/// copy when their version changes. Returns the folder to load extensions
/// from, or None when there's nothing to load.
pub fn prepare(dir: &Path) -> Option<PathBuf> {
    let Some((src, version)) = find_ublock() else {
        crate::log::line("youtube: uBlock Origin not found in Edge or Chrome; no ad blocking");
        return None;
    };
    let dest = dir.join("ublock-origin");
    let stamp = dir.join("ublock-origin.version");
    if fs::read_to_string(&stamp).ok().as_deref() != Some(version.as_str()) {
        let _ = fs::remove_dir_all(&dest);
        if let Err(e) = copy_dir(&src, &dest) {
            crate::log::line(&format!("youtube: couldn't copy uBlock Origin: {e}"));
            return None;
        }
        let _ = fs::write(&stamp, &version);
        crate::log::line(&format!("youtube: uBlock Origin {version} copied from {}", src.display()));
    }
    Some(dir.to_path_buf())
}

/// The newest uBlock Origin folder in any Edge or Chrome profile.
fn find_ublock() -> Option<(PathBuf, String)> {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").ok()?);
    let roots = [local.join("Microsoft\\Edge\\User Data"), local.join("Google\\Chrome\\User Data")];
    let mut best: Option<(PathBuf, String)> = None;
    for root in roots {
        let Ok(profiles) = fs::read_dir(&root) else { continue };
        for profile in profiles.flatten() {
            for id in UBLOCK_IDS {
                let Ok(versions) = fs::read_dir(profile.path().join("Extensions").join(id)) else { continue };
                for v in versions.flatten() {
                    let name = v.file_name().to_string_lossy().to_string();
                    if v.path().join("manifest.json").exists() && best.as_ref().map_or(true, |(_, b)| newer(&name, b)) {
                        best = Some((v.path(), name));
                    }
                }
            }
        }
    }
    best
}

/// Compares "1.62.0_0"-style versions number by number.
fn newer(a: &str, b: &str) -> bool {
    let nums = |s: &str| s.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u64>().ok()).collect::<Vec<_>>();
    nums(a) > nums(b)
}

fn copy_dir(src: &Path, dest: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
