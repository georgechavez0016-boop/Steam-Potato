//! Finding Steam and its library art (for ambient mode).

use base64::Engine;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Registry::*;

/// Steam's install folder, from the registry.
pub fn steam_path() -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(HSTRING::from("Software\\Valve\\Steam").as_ptr()),
            PCWSTR(HSTRING::from("SteamPath").as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        );
        if ok.is_err() {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
        Some(s.replace('/', "\\"))
    }
}

/// Wide "hero" images from Steam's library cache, newest first, as data URLs.
/// Only games the user has looked at in their library are cached, which suits
/// ambient mode: it shows their own games.
pub fn hero_art(max: usize) -> Vec<String> {
    let Some(root) = steam_path() else { return vec![] };
    let dir = std::path::Path::new(&root).join("appcache").join("librarycache");
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    walk(&dir, 0, &mut files);
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files
        .into_iter()
        .take(max)
        .filter_map(|(_, p)| std::fs::read(&p).ok())
        .map(|bytes| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
        .collect()
}

fn walk(dir: &std::path::Path, depth: u32, out: &mut Vec<(std::time::SystemTime, std::path::PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 1 {
            walk(&p, depth + 1, out);
        } else {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            // Old layout: <appid>_library_hero.jpg; new layout: <appid>\library_hero.jpg.
            if name.ends_with("library_hero.jpg") {
                if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                    out.push((t, p));
                }
            }
        }
    }
}
