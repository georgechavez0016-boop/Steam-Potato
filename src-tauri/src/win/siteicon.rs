//! Streaming-service logos, fetched at run time from each site's own
//! published icon (apple-touch-icon, the largest `<link rel="icon">`, or
//! /favicon.ico) and cached on disk. No logo files ship with the app, and
//! the images are shown as served: never recoloured, cropped or stretched.

use base64::Engine;
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 Edg/131.0";
const MAX_BYTES: u64 = 1_500_000;
const EXTS: [&str; 6] = ["png", "svg", "ico", "jpg", "webp", "gif"];

static IN_FLIGHT: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// `https://host` for a service URL (`youtube-tv` is YouTube).
pub fn origin(url: &str) -> Option<String> {
    let url = if url == "youtube-tv" { "https://www.youtube.com" } else { url };
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    Some(format!("https://{host}"))
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    // "icons2": the picker now compares real sizes, so earlier picks are redone.
    base.join("SteamedPotato").join("icons2")
}

/// The cached logo for this site as a data URL, if it was fetched before.
pub fn cached(origin: &str) -> Option<String> {
    let host = origin.trim_start_matches("https://");
    for ext in EXTS {
        let p = cache_dir().join(format!("{host}.{ext}"));
        if let Ok(bytes) = std::fs::read(&p) {
            if !bytes.is_empty() {
                return Some(data_url(ext, &bytes));
            }
        }
    }
    None
}

struct InFlightGuard(String);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut g) = IN_FLIGHT.lock() {
            if let Some(set) = g.as_mut() {
                set.remove(&self.0);
            }
        }
    }
}

/// Fetch the site's logo in the background; `done` is called after a logo is saved.
pub fn fetch_later(origin: String, done: impl FnOnce() + Send + 'static) {
    {
        let Ok(mut g) = IN_FLIGHT.lock() else { return };
        if !g.get_or_insert_with(HashSet::new).insert(origin.clone()) {
            return;
        }
    }
    std::thread::spawn(move || {
        let _guard = InFlightGuard(origin.clone());
        if let Some((ext, bytes)) = fetch(&origin) {
            let dir = cache_dir();
            let _ = std::fs::create_dir_all(&dir);
            let host = origin.trim_start_matches("https://");
            if std::fs::write(dir.join(format!("{host}.{ext}")), &bytes).is_ok() {
                done();
            }
        }
    });
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(8)).user_agent(UA).build()
}

fn download_icon(a: &ureq::Agent, url: &str) -> Option<(u32, &'static str, Vec<u8>)> {
    let r = a.get(url).call().ok()?;
    let mut bytes = Vec::new();
    r.into_reader().take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    let mut ext = sniff(&bytes)?;
    if ext == "ico" {
        if let Some(png) = largest_png_in_ico(&bytes) {
            bytes = png;
            ext = "png";
        }
    }
    Some((pixel_size(ext, &bytes), ext, bytes))
}

fn fallback_url(origin: &str) -> String {
    let host = origin.trim_start_matches("https://");
    format!("https://www.google.com/s2/favicons?domain={host}&sz=128")
}

fn fetch(origin: &str) -> Option<(&'static str, Vec<u8>)> {
    let a = agent();
    let mut candidates = Vec::new();
    if let Ok(r) = a.get(&format!("{origin}/")).call() {
        let mut html = String::new();
        let _ = r.into_reader().take(MAX_BYTES).read_to_string(&mut html);
        candidates = icon_links(&html, origin);
        // A web app manifest often lists 192 and 512 px icons.
        for m in manifest_links(&html, origin) {
            if let Ok(r) = a.get(&m).call() {
                let mut json = String::new();
                let _ = r.into_reader().take(MAX_BYTES).read_to_string(&mut json);
                candidates.extend(manifest_icons(&json, &m, origin));
            }
        }
    }
    candidates.push((180, format!("{origin}/apple-touch-icon.png")));
    candidates.push((1, format!("{origin}/favicon.ico")));
    candidates.sort_by(|x, y| y.0.cmp(&x.0));
    candidates.dedup_by(|x, y| x.1 == y.1);
    // Download the likeliest few and keep the one that is really the largest
    // (the sizes a page claims aren't always right).
    let mut best: Option<(u32, &'static str, Vec<u8>)> = None;
    for (_, url) in candidates.into_iter().take(8) {
        let Some((px, ext, bytes)) = download_icon(&a, &url) else { continue };
        if best.as_ref().is_none_or(|b| px > b.0) {
            best = Some((px, ext, bytes));
        }
        if px >= 512 {
            break;
        }
    }
    if best.is_none() {
        best = download_icon(&a, &fallback_url(origin));
    }
    best.map(|(_, e, b)| (e, b))
}

/// Real width of an image: vector counts as huge, ICO by its biggest entry.
fn pixel_size(ext: &str, b: &[u8]) -> u32 {
    match ext {
        "svg" => 4096,
        "png" if b.len() > 24 => u32::from_be_bytes([b[16], b[17], b[18], b[19]]),
        "ico" if b.len() > 6 => {
            let n = u16::from_le_bytes([b[4], b[5]]) as usize;
            (0..n)
                .filter_map(|i| b.get(6 + i * 16).map(|&w| if w == 0 { 256 } else { w as u32 }))
                .max()
                .unwrap_or(16)
        }
        _ => 64,
    }
}

/// The biggest PNG stored inside an .ico, if it holds any.
fn largest_png_in_ico(b: &[u8]) -> Option<Vec<u8>> {
    let n = u16::from_le_bytes([*b.get(4)?, *b.get(5)?]) as usize;
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..n {
        let e = b.get(6 + i * 16..6 + i * 16 + 16)?;
        let w = if e[0] == 0 { 256 } else { e[0] as u32 };
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let off = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        let data = b.get(off..off.checked_add(size)?)?;
        if data.starts_with(b"\x89PNG") && best.is_none_or(|x| w > x.0) {
            best = Some((w, data));
        }
    }
    best.map(|(_, d)| d.to_vec())
}

fn manifest_links(html: &str, origin: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(start) = lower[i..].find("<link") {
        let s = i + start;
        let Some(len) = lower[s..].find('>') else { break };
        let tag = &html[s..s + len];
        i = s + len;
        if attr(tag, "rel").is_some_and(|r| r.eq_ignore_ascii_case("manifest")) {
            if let Some(u) = attr(tag, "href").and_then(|h| absolute(&h.replace("&amp;", "&"), origin)) {
                out.push(u);
            }
        }
    }
    out.truncate(2);
    out
}

/// Icons listed in a web app manifest, resolved against the manifest's URL.
fn manifest_icons(json: &str, manifest_url: &str, origin: &str) -> Vec<(u32, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let base_dir = manifest_url.rsplit_once('/').map(|(d, _)| d).unwrap_or(origin);
    let mut out = Vec::new();
    for icon in v.get("icons").and_then(|i| i.as_array()).into_iter().flatten() {
        let Some(src) = icon.get("src").and_then(|s| s.as_str()) else { continue };
        // "monochrome" icons are meant to be recoloured; skip them.
        if icon.get("purpose").and_then(|p| p.as_str()).is_some_and(|p| p.contains("monochrome")) {
            continue;
        }
        let size = icon
            .get("sizes")
            .and_then(|s| s.as_str())
            .and_then(|s| s.split_whitespace().filter_map(|x| x.split('x').next()?.parse::<u32>().ok()).max())
            .unwrap_or(192);
        let url = if src.starts_with('/') || src.starts_with("https://") || src.starts_with("//") {
            absolute(src, origin)
        } else if !src.contains(':') {
            Some(format!("{base_dir}/{src}"))
        } else {
            None
        };
        if let Some(u) = url {
            out.push((size.min(1024), u));
        }
    }
    out
}

/// `<link rel="...icon..." href=... sizes=...>` tags, scored by size.
/// `mask-icon` is skipped: it's a one-colour shape meant to be recoloured.
fn icon_links(html: &str, origin: &str) -> Vec<(u32, String)> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(start) = lower[i..].find("<link") {
        let s = i + start;
        let Some(len) = lower[s..].find('>') else { break };
        let tag = &html[s..s + len];
        i = s + len;
        let Some(rel) = attr(tag, "rel") else { continue };
        let rel = rel.to_ascii_lowercase();
        if !rel.split_whitespace().any(|r| r == "icon" || r == "apple-touch-icon" || r == "apple-touch-icon-precomposed") {
            continue;
        }
        let Some(href) = attr(tag, "href") else { continue };
        let sizes = attr(tag, "sizes").unwrap_or_default().to_ascii_lowercase();
        let mut score = sizes
            .split_whitespace()
            .filter_map(|s| s.split('x').next()?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        if score == 0 {
            score = if sizes.contains("any") || href.to_ascii_lowercase().ends_with(".svg") {
                512
            } else if rel.contains("apple-touch-icon") {
                180
            } else {
                32
            };
        }
        if let Some(url) = absolute(&href.replace("&amp;", "&"), origin) {
            out.push((score.min(1024), url));
        }
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(name) {
        let at = from + p;
        from = at + name.len();
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let rest = lower[from..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let vstart = tag.len() - rest.len() + 1;
        let v = tag[vstart..].trim_start();
        return Some(match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?.to_string(),
            _ => v.split(|c: char| c.is_whitespace() || c == '/').next()?.to_string(),
        });
    }
    None
}

fn absolute(href: &str, origin: &str) -> Option<String> {
    let u = if href.starts_with("https://") {
        href.to_string()
    } else if let Some(r) = href.strip_prefix("//") {
        format!("https://{r}")
    } else if href.starts_with('/') {
        format!("{origin}{href}")
    } else if href.starts_with("http:") || href.starts_with("data:") || href.contains(':') {
        return None;
    } else {
        format!("{origin}/{href}")
    };
    Some(u)
}

fn has_event_handler(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i] == b'o'
            && bytes[i + 1] == b'n'
            && (i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'/')
        {
            let mut j = i + 2;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            if j > i + 2 {
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'=' {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.len() < 16 {
        return None;
    }
    if b.starts_with(b"\x89PNG") {
        Some("png")
    } else if b.starts_with(&[0, 0, 1, 0]) {
        Some("ico")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        let head = String::from_utf8_lossy(&b[..b.len().min(512)]).to_ascii_lowercase();
        if !head.contains("<svg") {
            return None;
        }
        let full = String::from_utf8_lossy(b).to_ascii_lowercase();
        (!full.contains("<script") && !has_event_handler(&full)).then_some("svg")
    }
}

fn data_url(ext: &str, bytes: &[u8]) -> String {
    let mime = match ext {
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "jpg" => "image/jpeg",
        e => return format!("data:image/{e};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_links() {
        let html = r#"<link rel="shortcut icon" href="/favicon.ico"><link rel="icon" sizes="192x192" href="//cdn.x.com/i192.png"><LINK REL="apple-touch-icon" HREF="apple.png"><link rel="mask-icon" href="/m.svg">"#;
        let v = icon_links(html, "https://www.x.com");
        assert_eq!(v, vec![(32, "https://www.x.com/favicon.ico".into()), (192, "https://cdn.x.com/i192.png".into()), (180, "https://www.x.com/apple.png".into())]);
        assert_eq!(origin("youtube-tv").unwrap(), "https://www.youtube.com");
        assert_eq!(origin("https://app.plex.tv/desktop").unwrap(), "https://app.plex.tv");
        let m = r#"{"icons":[{"src":"icons/i512.png","sizes":"512x512"},{"src":"/m.png","sizes":"96x96","purpose":"monochrome"}]}"#;
        assert_eq!(manifest_icons(m, "https://www.x.com/static/manifest.json", "https://www.x.com"), vec![(512, "https://www.x.com/static/icons/i512.png".into())]);
        assert_eq!(manifest_links(r#"<link rel="manifest" href="/manifest.json">"#, "https://www.x.com"), vec!["https://www.x.com/manifest.json".to_string()]);
        assert_eq!(fallback_url("https://www.crunchyroll.com"), "https://www.google.com/s2/favicons?domain=www.crunchyroll.com&sz=128");
    }
}
