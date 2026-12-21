//! User settings, stored as JSON in %APPDATA%\SteamedPotato\config.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Pin {
    /// Name shown under the tile.
    pub name: String,
    /// What to open: a path to an .exe or .lnk, a URL, a `shell:AppsFolder\...` id,
    /// or one of the built-in targets `discord:` (our Discord tab).
    pub target: String,
    /// Optional arguments for an .exe target.
    pub args: String,
    /// Where to read the icon from, if not from `target`.
    pub icon: String,
    /// Open in Mouse mode (the pad drives the cursor). Unset means the
    /// default: on, except for Big Picture and our Discord tab.
    pub mouse: Option<bool>,
}

impl Pin {
    /// Whether launching this pin turns on Mouse mode.
    pub fn opens_in_mouse(&self) -> bool {
        self.mouse.unwrap_or(!matches!(self.target.as_str(), "steam://open/bigpicture" | "discord:"))
    }
}

impl Default for Pin {
    fn default() -> Self {
        Pin { name: String::new(), target: String::new(), args: String::new(), icon: String::new(), mouse: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub name: String,
    /// `youtube-tv` opens YouTube's TV layout inside Steamed Potato; anything else is a URL.
    pub url: String,
    /// Optional Start-menu app name to prefer when installed (e.g. "Netflix").
    pub app: String,
    pub tint: String,
}

impl Default for Service {
    fn default() -> Self {
        Service { name: String::new(), url: String::new(), app: String::new(), tint: "#1F2733".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Buttons held together to open or hide the menu.
    pub combo: Vec<String>,
    /// How long the combo must be held, in milliseconds.
    pub combo_hold_ms: u64,
    /// Battery percent below which a low-battery pop-up is shown.
    pub low_battery_percent: i32,
    /// Minutes idle on Home before ambient mode starts. 0 turns it off.
    pub ambient_minutes: u32,
    /// Mouse-mode cursor speed in pixels per frame at full stick.
    pub mouse_speed: f32,
    /// Small clicks on Steam Controllers as you move around the menu.
    pub haptics: bool,
    /// Click strength in dB (negative is softer).
    pub haptic_gain: i8,
    /// A short pop-up naming the control mode each time it changes.
    pub mode_toasts: bool,
    /// The menu's look: "glass" (Frosted glass), "classic" or "blocks" (Bold colour blocks).
    pub theme: String,
    /// Start with Windows (the sign-in Run entry).
    pub start_with_windows: bool,
    /// The first-run setup has been finished or skipped. Files from before
    /// this field read as false, so an upgrade shows setup once too.
    pub setup_done: bool,
    pub pins: Vec<Pin>,
    pub services: Vec<Service>,
    /// Default Watch tiles this settings file has already been given, so a
    /// tile added in a later version shows up once without overriding the
    /// user's own list.
    pub seen_services: Vec<String>,
    /// Friendly name of this PC, shown on the Cast card.
    pub pc_name: String,
    /// Look for a new version on GitHub every few hours.
    pub update_check: bool,
    /// A version the user chose to skip; it isn't offered again (newer ones are).
    pub skipped_version: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            combo: vec!["back".into(), "start".into()],
            combo_hold_ms: 500,
            low_battery_percent: 20,
            ambient_minutes: 10,
            mouse_speed: 22.0,
            haptics: true,
            haptic_gain: -4,
            mode_toasts: true,
            theme: "glass".into(),
            start_with_windows: true,
            setup_done: false,
            pins: vec![
                Pin { name: "Big Picture".into(), target: "steam://open/bigpicture".into(), icon: "steam".into(), ..Default::default() },
                Pin { name: "Browser".into(), target: "https://www.google.com".into(), icon: "browser".into(), ..Default::default() },
                Pin { name: "Files".into(), target: "explorer.exe".into(), icon: "C:\\Windows\\explorer.exe".into(), ..Default::default() },
                Pin { name: "Discord".into(), target: "discord:".into(), icon: "discord".into(), ..Default::default() },
            ],
            services: vec![
                Service { name: "YouTube".into(), url: "youtube-tv".into(), app: String::new(), tint: "#3A1518".into() },
                Service { name: "Netflix".into(), url: "https://www.netflix.com".into(), app: "Netflix".into(), tint: "#2E1012".into() },
                Service { name: "Twitch".into(), url: "https://www.twitch.tv".into(), app: String::new(), tint: "#24163D".into() },
                Service { name: "Plex".into(), url: "https://app.plex.tv".into(), app: "Plex".into(), tint: "#2E2610".into() },
                Service { name: "Spotify".into(), url: "https://open.spotify.com".into(), app: "Spotify".into(), tint: "#102E1C".into() },
                Service { name: "Dropout".into(), url: "https://www.dropout.tv".into(), app: String::new(), tint: "#2E2A10".into() },
                Service { name: "Crunchyroll".into(), url: "https://www.crunchyroll.com".into(), app: "Crunchyroll".into(), tint: "#3A1E0E".into() },
                Service { name: "Hulu".into(), url: "https://www.hulu.com".into(), app: "Hulu".into(), tint: "#0E2E1D".into() },
            ],
            seen_services: Vec::new(),
            pc_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this PC".into()),
            update_check: true,
            skipped_version: String::new(),
        }
    }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("SteamedPotato")
}

fn path() -> PathBuf {
    dir().join("config.json")
}

/// Buttons a menu combo may use. The face buttons and directions are left out
/// on purpose: they would also act in games every time the combo is pressed.
pub const COMBO_BUTTONS: &[&str] = &["back", "start", "lb", "rb", "ls", "rs", "guide"];

/// A usable menu combo: at least two different buttons, all from the list.
pub fn combo_ok(list: &[String]) -> bool {
    let mut unique: Vec<&str> = list.iter().map(String::as_str).collect();
    unique.sort();
    unique.dedup();
    unique.len() >= 2 && unique.len() == list.len() && list.iter().all(|b| COMBO_BUTTONS.contains(&b.as_str()))
}

/// Why the settings file couldn't be read at start-up, if it couldn't.
static LOAD_ERROR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn load_error() -> Option<&'static str> {
    LOAD_ERROR.get().map(|s| s.as_str())
}

pub fn load() -> Config {
    match std::fs::read_to_string(path()) {
        Ok(text) => match serde_json::from_str::<Config>(&text) {
            Ok(mut cfg) => {
                if !combo_ok(&cfg.combo) {
                    // A hand-edited combo like ["start", "start"] would be one
                    // button that also acts in every game. Use the default for
                    // this run and say so, but leave the file as it is.
                    crate::log::line(&format!("config.json: menu combo {:?} isn't valid, using back + start", cfg.combo));
                    let _ = LOAD_ERROR.set(format!("Menu combo \"{}\" isn't two different buttons, so Back + Start is used.", cfg.combo.join(" + ")));
                    let _ = std::fs::copy(path(), dir().join("config.broken.json"));
                    cfg.combo = Config::default().combo;
                    add_new_services(&mut cfg);
                    return cfg;
                }
                if add_new_services(&mut cfg) {
                    let _ = save(&cfg);
                }
                cfg
            }
            Err(e) => {
                // Run on the defaults, but say so (see main.rs) and keep a copy
                // of the file, so a typo doesn't quietly cost the user their
                // pins and combo. The file itself is left as it is.
                let _ = std::fs::copy(path(), dir().join("config.broken.json"));
                crate::log::line(&format!("config.json unreadable: {e}"));
                let _ = LOAD_ERROR.set(format!("Line {}, column {}: {}. Default settings are in use.", e.line(), e.column(), short(&e)));
                Config::default()
            }
        },
        Err(_) => {
            let cfg = Config::default();
            let _ = save(&cfg);
            cfg
        }
    }
}

/// Give an existing settings file any default Watch tile it hasn't had yet.
/// Returns true if anything changed.
fn add_new_services(cfg: &mut Config) -> bool {
    let defaults = Config::default().services;
    if cfg.seen_services.is_empty() {
        // Files from before this field: everything already listed counts as
        // seen, and so do the five original tiles, whether kept or removed.
        cfg.seen_services = defaults.iter().take(5).map(|s| s.url.clone()).collect();
    }
    let mut changed = false;
    for d in defaults {
        if cfg.seen_services.contains(&d.url) {
            continue;
        }
        cfg.seen_services.push(d.url.clone());
        if !cfg.services.iter().any(|s| s.url == d.url) {
            cfg.services.push(d);
        }
        changed = true;
    }
    changed
}

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Write `data` to a sibling temp file and rename it into place, so a crash
/// mid-write never leaves a half-written file behind.
pub(crate) fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().ok_or_else(|| std::io::Error::other("no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    std::fs::write(&tmp, data)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    if load_error().is_some() {
        crate::log::line("config.json: refusing to overwrite file with a load error");
        return Err(std::io::Error::other("config.json has a load error; refusing to overwrite"));
    }
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::other(format!("serialize config.json: {e}")))?;
    write_atomic(&path(), text.as_bytes())
}

/// serde's message without the trailing "at line X column Y" we show already.
fn short(e: &serde_json::Error) -> String {
    let msg = e.to_string();
    match msg.rfind(" at line ") {
        Some(i) => msg[..i].chars().take(60).collect(),
        None => msg.chars().take(60).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_needs_two_different_allowed_buttons() {
        let c = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(combo_ok(&c(&["back", "start"])));
        assert!(combo_ok(&c(&["lb", "rb", "start"])));
        assert!(!combo_ok(&c(&["start", "start"])));
        assert!(!combo_ok(&c(&["back"])));
        assert!(!combo_ok(&c(&["back", "a"])));
        assert!(!combo_ok(&c(&[])));
    }
}
