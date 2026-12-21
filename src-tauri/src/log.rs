//! A small text log at %LOCALAPPDATA%\\SteamedPotato\\steamed-potato.log, for
//! testers to send back. Starts over once it passes 1 MB.

use std::io::Write;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn line(msg: &str) {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::path::PathBuf::from(local).join("SteamedPotato");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("steamed-potato.log");
    let big = std::fs::metadata(&path).map(|m| m.len() > 1_000_000).unwrap_or(false);
    let file = std::fs::OpenOptions::new().create(true).append(!big).write(true).truncate(big).open(&path);
    if let Ok(mut f) = file {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{secs} {msg}");
    }
}
