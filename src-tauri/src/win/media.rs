//! What's playing in other apps (Spotify, a browser tab, ...), read from the
//! same Windows media controls (SMTC) that drive the Windows volume pop-up,
//! and play/pause/skip for it. Issue #42.
//!
//! Prototype backend: the Home card that shows it waits on George's design
//! pick, so nothing in the UI listens to the "media" event yet.

use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::Serialize;
use windows::core::Result;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;

use crate::state::{self, Mode};

/// What the menu needs to draw the card. Position is as of `sent_ms`, so the
/// page can run the progress bar itself between updates.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MediaInfo {
    /// The app's id as Windows knows it, e.g. "Spotify.exe" or "MSEdge".
    pub app_id: String,
    /// A name to show: "Spotify", "Edge", ...
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_prev: bool,
    /// Seconds into the track, or -1 when the app doesn't say.
    pub position: f64,
    /// Track length in seconds, or -1 when the app doesn't say.
    pub duration: f64,
    /// Cover art as a data: URL, when the app gives one.
    pub art: Option<String>,
    pub sent_ms: u64,
}

impl MediaInfo {
    /// Everything but the clock: a change here is worth telling the page.
    fn same_track_state(&self, o: &MediaInfo) -> bool {
        self.app_id == o.app_id && self.title == o.title && self.artist == o.artist
            && self.playing == o.playing && self.can_next == o.can_next && self.can_prev == o.can_prev
            && self.can_play_pause == o.can_play_pause && self.art.is_some() == o.art.is_some()
    }
}

/// A friendlier name for the ids Windows gives media apps.
pub fn app_name(id: &str) -> String {
    let base = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let base = base.split('!').next().unwrap_or(base);
    let lower = base.to_ascii_lowercase();
    let known = [
        ("spotify", "Spotify"), ("msedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"),
        ("308046b0af4a39cb", "Firefox"), ("brave", "Brave"), ("opera", "Opera"), ("vlc", "VLC"),
        ("zunemusic", "Media Player"), ("zunevideo", "Films & TV"), ("applemusic", "Apple Music"),
        ("tidal", "TIDAL"), ("deezer", "Deezer"), ("plex", "Plex"), ("foobar2000", "foobar2000"),
        ("musicbee", "MusicBee"), ("discord", "Discord"), ("steamwebhelper", "Steam"),
    ];
    for (k, name) in known {
        if lower.contains(k) { return name.to_string(); }
    }
    let trimmed = base.trim_end_matches(".exe").trim_end_matches(".EXE");
    if trimmed.is_empty() { "Media".to_string() } else { trimmed.to_string() }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Windows times count 100 ns steps from 1601; this is "now" in those units.
fn now_ticks() -> i64 {
    const EPOCH_DIFF_SECS: i64 = 11_644_473_600;
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (d.as_secs() as i64 + EPOCH_DIFF_SECS) * 10_000_000 + (d.subsec_nanos() / 100) as i64
}

fn manager() -> Result<Manager> {
    Manager::RequestAsync()?.join()
}

/// The session Windows itself would show in its media pop-up.
fn session() -> Result<Option<Session>> {
    Ok(manager()?.GetCurrentSession().ok())
}

/// Art is fetched once per track: the same song keeps its picture.
static ART: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);

fn art_for(key: &str, props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<String> {
    if let Some((k, a)) = ART.lock().ok()?.as_ref() {
        if k == key { return a.clone(); }
    }
    let art = read_art(props).ok().flatten();
    if let Ok(mut g) = ART.lock() { *g = Some((key.to_string(), art.clone())); }
    art
}

fn read_art(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Option<String>> {
    let Ok(thumb) = props.Thumbnail() else { return Ok(None) };
    let stream = thumb.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    // A cover is a few hundred KB at most; anything huge is skipped.
    if size == 0 || size > 4 * 1024 * 1024 { return Ok(None); }
    let mime = stream.ContentType().map(|s| s.to_string()).unwrap_or_default();
    let mime = if mime.starts_with("image/") { mime } else { "image/png".to_string() };
    let reader = DataReader::CreateDataReader(&stream)?;
    let n = reader.LoadAsync(size as u32)?.join()?;
    let mut buf = vec![0u8; n as usize];
    reader.ReadBytes(&mut buf)?;
    Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(buf))))
}

/// What's playing now, or None when no app has a media session.
pub fn current() -> Result<Option<MediaInfo>> {
    let Some(s) = session()? else { return Ok(None) };
    let app_id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
    let album = props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default();
    // A session with no title is an app that registered and played nothing yet.
    if title.is_empty() { return Ok(None); }

    let (mut playing, mut can_pp, mut can_next, mut can_prev) = (false, false, false, false);
    if let Ok(pb) = s.GetPlaybackInfo() {
        playing = pb.PlaybackStatus().map(|st| st == Status::Playing).unwrap_or(false);
        if let Ok(c) = pb.Controls() {
            can_pp = c.IsPlayPauseToggleEnabled().unwrap_or(false)
                || c.IsPauseEnabled().unwrap_or(false) || c.IsPlayEnabled().unwrap_or(false);
            can_next = c.IsNextEnabled().unwrap_or(false);
            can_prev = c.IsPreviousEnabled().unwrap_or(false);
        }
    }

    let (mut position, mut duration) = (-1.0, -1.0);
    if let Ok(t) = s.GetTimelineProperties() {
        let start = t.StartTime().map(|x| x.Duration).unwrap_or(0);
        let end = t.EndTime().map(|x| x.Duration).unwrap_or(0);
        let pos = t.Position().map(|x| x.Duration).unwrap_or(0);
        if end > start {
            duration = (end - start) as f64 / 1e7;
            let mut p = (pos - start) as f64 / 1e7;
            // Apps only update the position now and then; while playing, add
            // the time since that update.
            if playing {
                if let Ok(upd) = t.LastUpdatedTime() {
                    let since = (now_ticks() - upd.UniversalTime) as f64 / 1e7;
                    if since > 0.0 && since < 24.0 * 3600.0 { p += since; }
                }
            }
            position = p.clamp(0.0, duration);
        }
    }

    let key = format!("{app_id}\u{1}{title}\u{1}{artist}\u{1}{album}");
    let art = art_for(&key, &props);
    Ok(Some(MediaInfo {
        app: app_name(&app_id), app_id, title, artist, album, playing,
        can_play_pause: can_pp, can_next, can_prev, position, duration, art, sent_ms: now_ms(),
    }))
}

/// "toggle", "next" or "prev". True when the app accepted it.
pub fn control(what: &str) -> Result<bool> {
    let Some(s) = session()? else { return Ok(false) };
    match what {
        "toggle" => s.TryTogglePlayPauseAsync()?.join(),
        "play" => s.TryPlayAsync()?.join(),
        "pause" => s.TryPauseAsync()?.join(),
        "next" => s.TrySkipNextAsync()?.join(),
        "prev" => s.TrySkipPreviousAsync()?.join(),
        _ => Ok(false),
    }
}

/// The exe file name an app id most likely belongs to ("spotify.exe").
fn exe_guess(id: &str) -> Option<String> {
    let base = id.rsplit(['\\', '/']).next().unwrap_or(id).to_ascii_lowercase();
    if base.ends_with(".exe") { return Some(base); }
    let known = [("msedge", "msedge.exe"), ("chrome", "chrome.exe"), ("308046b0af4a39cb", "firefox.exe"),
        ("firefox", "firefox.exe"), ("brave", "brave.exe"), ("opera", "opera.exe"), ("spotify", "spotify.exe")];
    known.iter().find(|(k, _)| base.contains(k)).map(|(_, e)| e.to_string())
}

/// The window to bring up for "Open Spotify": one whose title names the track
/// (a browser tab, Spotify's own "Artist - Title"), else any window of that app.
pub fn find_window(m: &MediaInfo) -> Option<isize> {
    let wins = super::wins::list();
    let exe = exe_guess(&m.app_id);
    // WinInfo.exe may be a full path: compare the file name.
    let is_exe = |w: &super::wins::WinInfo, e: &str| {
        w.exe.rsplit(['\\', '/']).next().unwrap_or(&w.exe).eq_ignore_ascii_case(e)
    };
    let same_app = |w: &&super::wins::WinInfo| exe.as_deref().map_or(true, |e| is_exe(w, e));
    let title = m.title.to_lowercase();
    wins.iter().filter(same_app).find(|w| !title.is_empty() && w.title.to_lowercase().contains(&title))
        .or_else(|| wins.iter().find(|w| exe.as_deref().is_some_and(|e| is_exe(w, e))))
        .or_else(|| wins.iter().find(|w| !title.is_empty() && w.title.to_lowercase().contains(&title)))
        .map(|w| w.hwnd)
}

/// While the menu is up, check every 1.5 s and send "media" to the menu when
/// the track or its state changes (null when nothing plays). Hidden, it only
/// sleeps, so games pay nothing for it.
pub fn start_watch() {
    std::thread::spawn(|| {
        let mut last: Option<Option<MediaInfo>> = None;
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            if !matches!(state::mode(), Mode::Menu) {
                // Send again on the next show, so the card is fresh.
                last = None;
                continue;
            }
            let now = current().unwrap_or(None);
            let changed = match (&last, &now) {
                (Some(Some(a)), Some(b)) => !a.same_track_state(b),
                (Some(None), None) => false,
                _ => true,
            };
            if changed {
                state::emit_main("media", serde_json::to_value(&now).unwrap_or_default());
            }
            last = Some(now);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::app_name;

    #[test]
    fn names_known_apps() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("MSEdge"), "Edge");
        assert_eq!(app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(app_name(r"C:\Program Files\Foo\foo.exe"), "foo");
        assert_eq!(app_name(""), "Media");
    }
}
