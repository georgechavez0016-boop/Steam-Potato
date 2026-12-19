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
    base.join("SteamPotato").join("icons")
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

/// Fetch the site's logo in the background, once per run; `done` is called
/// after a logo is saved.
pub fn fetch_later(origin: String, done: impl FnOnce() + Send + 'static) {
    {
        let mut g = IN_FLIGHT.lock().unwrap();
        if !g.get_or_insert_with(HashSet::new).insert(origin.clone()) {
            return;
        }
    }
    std::thread::spawn(move || {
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

fn fetch(origin: &str) -> Option<(&'static str, Vec<u8>)> {
    let a = agent();
    let mut candidates = Vec::new();
    if let Ok(r) = a.get(&format!("{origin}/")).call() {
        let mut html = String::new();
        let _ = r.into_reader().take(MAX_BYTES).read_to_string(&mut html);
        candidates = icon_links(&html, origin);
    }
    candidates.push((1, format!("{origin}/favicon.ico")));
    candidates.sort_by(|x, y| y.0.cmp(&x.0));
    candidates.dedup_by(|x, y| x.1 == y.1);
    for (_, url) in candidates {
        let Ok(r) = a.get(&url).call() else { continue };
        let mut bytes = Vec::new();
        if r.into_reader().take(MAX_BYTES).read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(ext) = sniff(&bytes) {
            return Some((ext, bytes));
        }
    }
    None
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
        (head.contains("<svg") && !head.contains("<script")).then_some("svg")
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
    }
}
