//! Auto updates from GitHub Releases, through tauri-plugin-updater.
//!
//! The app reads `latest.json` from the newest GitHub Release (the endpoint is
//! in tauri.conf.json), and only installs a setup file whose minisign signature
//! matches the public key there. The app itself has no Authenticode signature
//! (George's call), so that signature is what stops a swapped download.
//!
//! It never interrupts a game: a found update waits until the menu is open,
//! then asks once (A updates, B later). Installing runs the setup in passive
//! mode, which closes the app, shows a small progress bar and starts it again.

use crate::state;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Duration;
use tauri_plugin_updater::{Update, UpdaterExt};

/// First check this long after start, so sign-in isn't slowed down.
const FIRST_CHECK: Duration = Duration::from_secs(90);
/// Then check this often while the app runs (it's always on).
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The update that was found and not yet installed or skipped.
static PENDING: Mutex<Option<Update>> = Mutex::new(None);
/// True while a download or install is running, so a second A press can't start another.
static BUSY: Mutex<bool> = Mutex::new(false);

/// What the menu shows about an update.
fn info(u: &Update) -> Value {
    json!({
        "version": u.version,
        "current": u.current_version,
        "notes": short_notes(u.body.as_deref().unwrap_or("")),
    })
}

/// Release notes trimmed for a TV prompt: the first few non-empty lines, no Markdown marks.
fn short_notes(body: &str) -> String {
    body.lines()
        .map(|l| l.trim().trim_start_matches(['#', '*', '-', ' ']).trim())
        .filter(|l| !l.is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(400)
        .collect()
}

/// Start the background checks. Does nothing when updates are turned off in
/// Settings at the time of each check.
pub fn spawn_checker() {
    std::thread::spawn(|| {
        std::thread::sleep(FIRST_CHECK);
        loop {
            if state::config().update_check {
                let _ = tauri::async_runtime::block_on(check(false));
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// Ask GitHub for a newer version. `manual` (Check now in Settings) also offers
/// a version the user skipped before. Returns the update's info, or null if
/// this is the newest version.
pub async fn check(manual: bool) -> Result<Value, String> {
    let app = state::app().ok_or("App not ready")?;
    if !has_real_key(app) {
        crate::log::line("update: no signing key set up in tauri.conf.json yet, so no checks");
        return Err("Updates aren't set up in this build yet".into());
    }
    let updater = app
        .updater_builder()
        .on_before_exit(|| crate::log::line("update: closing for the setup"))
        .build()
        .map_err(|e| e.to_string())?;
    let found = match updater.check().await {
        Ok(f) => f,
        Err(e) => {
            crate::log::line(&format!("update: check failed: {e}"));
            return Err(friendly(&e.to_string()));
        }
    };
    let Some(u) = found else {
        crate::log::line("update: this is the newest version");
        *PENDING.lock().unwrap() = None;
        return Ok(Value::Null);
    };
    let skipped = state::config().skipped_version == u.version;
    crate::log::line(&format!("update: {} is available{}", u.version, if skipped { " (skipped before)" } else { "" }));
    if skipped && !manual {
        return Ok(Value::Null);
    }
    let out = info(&u);
    *PENDING.lock().unwrap() = Some(u);
    state::emit_main("update-available", out.clone());
    Ok(out)
}

/// The update waiting to be offered, if any.
pub fn pending() -> Value {
    PENDING.lock().unwrap().as_ref().map(info).unwrap_or(Value::Null)
}

/// Don't offer this version again (a newer one will still be offered).
pub fn skip() {
    if let Some(u) = PENDING.lock().unwrap().take() {
        crate::log::line(&format!("update: skipping {}", u.version));
        state::update_config(|c| c.skipped_version = u.version.clone());
    }
}

/// Not now: forget the offer until the next check finds it again.
pub fn later() {
    PENDING.lock().unwrap().take();
}

struct BusyGuard;
impl Drop for BusyGuard {
    fn drop(&mut self) {
        *BUSY.lock().unwrap() = false;
    }
}

/// Download, check the signature and run the setup. Sends "update-progress"
/// events with the percent done. On success the app exits here and the setup
/// starts the new version, so this only returns on failure.
pub async fn install() -> Result<(), String> {
    let Some(u) = PENDING.lock().unwrap().clone() else { return Err("No update to install".into()) };
    let _busy = {
        let mut busy = BUSY.lock().unwrap();
        if *busy {
            return Err("Already updating".into());
        }
        *busy = true;
        BusyGuard
    };
    crate::log::line(&format!("update: downloading {}", u.version));
    let mut done: u64 = 0;
    let mut last_pct = u64::MAX;
    let bytes = u
        .download(
            |chunk, total| {
                done += chunk as u64;
                if let Some(t) = total.filter(|t| *t > 0) {
                    let pct = (done * 100 / t).min(100);
                    if pct != last_pct {
                        last_pct = pct;
                        state::emit_main("update-progress", json!({ "percent": pct }));
                    }
                }
            },
            || state::emit_main("update-progress", json!({ "percent": 100, "installing": true })),
        )
        .await;
    let bytes = match bytes {
        Ok(b) => b,
        Err(e) => {
            crate::log::line(&format!("update: download failed: {e}"));
            return Err(friendly(&e.to_string()));
        }
    };
    crate::log::line(&format!("update: installing {}; the app restarts", u.version));
    // Give the page a moment to show "Installing", then hand over to the setup.
    let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_millis(600))).await;
    let res = u.install(bytes);
    // Only reached if the setup couldn't start.
    res.map_err(|e| {
        crate::log::line(&format!("update: install failed: {e}"));
        friendly(&e.to_string())
    })
}

/// False while tauri.conf.json still has the placeholder instead of a real
/// public key: nothing could be verified, so nothing is offered.
fn has_real_key(app: &tauri::AppHandle) -> bool {
    let key = app.config().plugins.0.get("updater").and_then(|u| u.get("pubkey")).and_then(|k| k.as_str()).unwrap_or("");
    !key.is_empty() && !key.starts_with("REPLACE_ME")
}

/// Short wording for the TV; the full error is in the log.
fn friendly(err: &str) -> String {
    let e = err.to_lowercase();
    if e.contains("signature") {
        "The download's signature didn't match, so it wasn't installed".into()
    } else if e.contains("404") || e.contains("not found") {
        "No release found on GitHub yet".into()
    } else if e.contains("dns") || e.contains("connect") || e.contains("timed out") || e.contains("network") {
        "Couldn't reach GitHub. Check the internet connection".into()
    } else {
        err.chars().take(90).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_trimmed_for_the_tv() {
        let body = "## What's new\n\n- Faster menu\n* Fixed pairing\n\nMore\nAnd more\nHidden";
        assert_eq!(short_notes(body), "What's new\nFaster menu\nFixed pairing\nMore");
        assert_eq!(short_notes(""), "");
        assert!(short_notes(&"x".repeat(1000)).len() <= 400);
    }

    #[test]
    fn errors_read_plainly() {
        assert!(friendly("signature verification failed").contains("signature"));
        assert!(friendly("status 404 Not Found").contains("No release"));
        assert!(friendly("error sending request: dns error").contains("internet"));
    }
}
