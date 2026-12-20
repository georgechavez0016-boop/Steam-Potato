//! User settings, stored as JSON in %APPDATA%\SteamPotato\config.json.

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
}

impl Default for Pin {
    fn default() -> Self {
        Pin { name: String::new(), target: String::new(), args: String::new(), icon: String::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub name: String,
    /// `youtube-tv` opens YouTube's TV layout inside Steam Potato; anything else is a URL.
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
    pub pins: Vec<Pin>,
    pub services: Vec<Service>,
    /// Friendly name of this PC, shown on the Cast card.
    pub pc_name: String,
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
            ],
            pc_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this PC".into()),
        }
    }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("SteamPotato")
}

fn path() -> PathBuf {
    dir().join("config.json")
}

/// Why the settings file couldn't be read at start-up, if it couldn't.
static LOAD_ERROR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn load_error() -> Option<&'static str> {
    LOAD_ERROR.get().map(|s| s.as_str())
}

pub fn load() -> Config {
    match std::fs::read_to_string(path()) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(cfg) => cfg,
            Err(e) => {
                // Run on the defaults, but say so (see main.rs) and keep a copy
                // of the file, so a typo doesn't quietly cost the user their
                // pins and combo. The file itself is left as it is.
                let _ = std::fs::copy(path(), dir().join("config.broken.json"));
                crate::log::line(&format!("config.json unreadable: {e}"));
                let _ = LOAD_ERROR.set(format!("Line {}: {}", e.line(), short(&e)));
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

pub fn save(cfg: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let text = serde_json::to_string_pretty(cfg).unwrap_or_default();
    std::fs::write(path(), text)
}

/// serde's message without the trailing "at line X column Y" we show already.
fn short(e: &serde_json::Error) -> String {
    let msg = e.to_string();
    match msg.rfind(" at line ") {
        Some(i) => msg[..i].chars().take(60).collect(),
        None => msg.chars().take(60).collect(),
    }
}
