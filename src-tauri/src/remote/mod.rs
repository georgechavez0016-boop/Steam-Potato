//! Phone remote: a small web page served on the home network. A phone scans
//! the QR code on the TV, the page opens in its browser (nothing to install),
//! and its trackpad, keyboard and buttons drive this PC over a WebSocket.
//!
//! Security, in short: pairing only works while the Phone card is open on the
//! TV and the menu is up, for 5 minutes at most. The QR code carries a
//! one-time secret; typing the address by hand asks for a 4-digit code, which changes after each pairing and after 5 wrong
//! tries. A paired phone keeps a random token (in phones.json) and every
//! WebSocket must show it. Remove paired phones on the card drops them all.
//! It's plain HTTP on the home network, like most TV remotes.

mod proto;

use crate::state;
use proto::{origin_ok, read_request, respond, websocket, Request};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const FIRST_PORT: u16 = 47800;
const MAX_CONNECTIONS: usize = 24;
/// Pairing closes on its own after this long, even if the card stays up.
const PAIRING_LIMIT: Duration = Duration::from_secs(5 * 60);

static PORT: AtomicU16 = AtomicU16::new(0);
static START_LOCK: Mutex<()> = Mutex::new(());
static OPEN_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);
/// Bumped when paired phones are removed, so open connections close.
pub(super) static GENERATION: AtomicU64 = AtomicU64::new(0);
static PAIRING: Mutex<Option<Pairing>> = Mutex::new(None);
static PHONES: OnceLock<Mutex<Vec<Phone>>> = OnceLock::new();
/// When each phone last connected, so the "connected" pop-up shows once, not
/// every time the phone's screen wakes and the page reconnects.
static LAST_HELLO: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

/// The pairing window, open while the Phone card is on the TV.
struct Pairing {
    secret: String,
    code: String,
    wrong: u32,
    streak: u32,
    backoff_until: Option<Instant>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Phone {
    pub(super) name: String,
    pub(super) token: String,
    added: u64,
}

// ---------- Paired phones (phones.json, next to config.json) ----------

fn phones_path() -> std::path::PathBuf {
    crate::config::dir().join("phones.json")
}

fn phones() -> &'static Mutex<Vec<Phone>> {
    PHONES.get_or_init(|| {
        let list = std::fs::read_to_string(phones_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Mutex::new(list)
    })
}

fn save_phones(list: &[Phone]) {
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = crate::config::write_atomic(&phones_path(), s.as_bytes());
    }
}

pub(super) fn phone_for(token: &str) -> Option<Phone> {
    if token.len() < 32 {
        return None;
    }
    phones().lock().unwrap().iter().find(|p| same(&p.token, token)).cloned()
}

/// Compare without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    if getrandom::fill(&mut buf).is_err() {
        // Never hand out a guessable secret.
        panic!("no random numbers from Windows");
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_code() -> String {
    let mut buf = [0u8; 4];
    if getrandom::fill(&mut buf).is_err() {
        panic!("no random numbers from Windows");
    }
    format!("{:04}", u32::from_le_bytes(buf) % 10000)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------- What the TV card calls ----------

/// Start the server if it isn't running. Done the first time the Phone card
/// opens, and at start when a phone is paired: Windows may ask once whether
/// Steamed Potato can use the network, so we don't listen before anyone wants it.
pub fn ensure_started() -> Result<u16, String> {
    let p = PORT.load(Ordering::Acquire);
    if p != 0 {
        return Ok(p);
    }
    let _guard = START_LOCK.lock().unwrap();
    let p = PORT.load(Ordering::Acquire);
    if p != 0 {
        return Ok(p);
    }
    let mut last_err = String::new();
    for port in FIRST_PORT..FIRST_PORT + 10 {
        match TcpListener::bind(("0.0.0.0", port)) {
            Ok(l) => {
                PORT.store(port, Ordering::Release);
                crate::log::line(&format!("phone remote: listening on port {port}"));
                std::thread::spawn(move || serve(l));
                return Ok(port);
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    crate::log::line(&format!("phone remote: couldn't listen: {last_err}"));
    Err(last_err)
}

/// At start: listen again if a phone was paired before.
pub fn start_if_paired() {
    if !phones().lock().unwrap().is_empty() {
        let _ = ensure_started();
    }
}

/// This PC's address on the home network: the one Windows would use to reach
/// the internet. Connecting a UDP socket sends nothing.
fn lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// Open the pairing window: a fresh secret for the QR code and a fresh code.
pub fn open_pairing() -> Value {
    let port = match ensure_started() {
        Ok(p) => p,
        Err(e) => return json!({ "error": format!("The phone remote couldn't start: {e}") }),
    };
    let Some(ip) = lan_ip() else {
        return json!({ "error": "This PC isn't on a network. Connect it to your home Wi-Fi or router." });
    };
    let secret = random_hex(16);
    let code = random_code();
    // Close this pairing window after the time limit, unless it was already
    // closed or replaced by a newer one (a newer secret).
    let mine = secret.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PAIRING_LIMIT);
        let still_open = PAIRING.lock().unwrap().as_ref().is_some_and(|p| p.secret == mine);
        if still_open {
            crate::log::line("phone remote: pairing timed out");
            close_pairing();
        }
    });
    *PAIRING.lock().unwrap() = Some(Pairing {
        secret: secret.clone(),
        code: code.clone(),
        wrong: 0,
        streak: 0,
        backoff_until: None,
    });
    let address = format!("{ip}:{port}");
    let url = format!("http://{address}/#p={secret}");
    json!({
        "address": address,
        "code": code,
        "qr": qr_svg(&url),
        "paired": phones().lock().unwrap().len(),
        "publicNetwork": on_public_network(),
    })
}

/// True when a network this PC is on is set to Public in Windows. Windows'
/// firewall blocks phones from reaching us there, even after "Allow", unless
/// the network is switched to Private (George's Ethernet was Public, 21 Dec).
fn on_public_network() -> bool {
    use windows::Win32::Networking::NetworkListManager::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(nlm) = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL) else { return false };
        let Ok(list) = nlm.GetNetworks(NLM_ENUM_NETWORK_CONNECTED) else { return false };
        let mut public = false;
        loop {
            let mut one: [Option<INetwork>; 1] = [None];
            let mut got = 0u32;
            if list.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            if let Some(net) = &one[0] {
                public |= net.GetCategory().is_ok_and(|c| c == NLM_NETWORK_CATEGORY_PUBLIC);
            }
        }
        public
    }
}

/// Stop accepting new phones. Called when the Phone card closes, when the
/// menu hides (so pairing never stays open behind a game) and after
/// `PAIRING_LIMIT`. Tells the menu, so the card doesn't show a dead code.
pub fn close_pairing() {
    let was_open = PAIRING.lock().unwrap().take().is_some();
    if was_open {
        state::emit_main("phone-pairing-closed", json!({}));
    }
}

/// Forget every paired phone and close their connections.
pub fn forget_all() -> usize {
    let mut list = phones().lock().unwrap();
    let n = list.len();
    list.clear();
    save_phones(&list);
    GENERATION.fetch_add(1, Ordering::Relaxed);
    LAST_HELLO.lock().unwrap().clear();
    n
}

fn qr_svg(url: &str) -> String {
    use qrcode::render::svg;
    match qrcode::QrCode::with_error_correction_level(url.as_bytes(), qrcode::EcLevel::M) {
        Ok(code) => code
            .render::<svg::Color>()
            .quiet_zone(false)
            .dark_color(svg::Color("#0A0F1E"))
            .light_color(svg::Color("#FFFFFF"))
            .build(),
        Err(_) => String::new(),
    }
}

// ---------- HTTP server & pairing ----------

fn serve(listener: TcpListener) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        // Only devices on the home network: if this PC is ever reachable from
        // the internet (a public IP, port forwarding), strangers get nothing.
        if !stream.peer_addr().is_ok_and(|a| from_home_network(a.ip())) {
            continue;
        }
        if OPEN_CONNECTIONS.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            continue;
        }
        OPEN_CONNECTIONS.fetch_add(1, Ordering::Relaxed);
        std::thread::spawn(move || {
            let _ = handle(stream);
            OPEN_CONNECTIONS.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

/// Private, link-local or loopback addresses: phones on the same network.
fn from_home_network(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        std::net::IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => from_home_network(std::net::IpAddr::V4(v4)),
            None => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80,
        },
    }
}

const PAGE: &str = include_str!("../../phone/index.html");
const STYLE: &str = include_str!("../../phone/phone.css");
const SCRIPT: &str = include_str!("../../phone/phone.js");
const LOGO: &str = include_str!("../../../ui/logo-small.svg");
const FONT: &[u8] = include_bytes!("../../../ui/fonts/DMSans.woff2");

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    let _ = s.set_nodelay(true);
    let Some(req) = read_request(&mut s) else { return Ok(()) };
    let (path, query) = req.path.split_once('?').unwrap_or((req.path.as_str(), ""));
    match (req.method.as_str(), path) {
        ("GET", "/ws") => websocket(s, &req, query),
        ("GET", "/") | ("GET", "/index.html") => respond(&mut s, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        ("GET", "/phone.css") => respond(&mut s, "200 OK", "text/css; charset=utf-8", STYLE.as_bytes()),
        ("GET", "/phone.js") => respond(&mut s, "200 OK", "text/javascript; charset=utf-8", SCRIPT.as_bytes()),
        ("GET", "/logo.svg") => respond(&mut s, "200 OK", "image/svg+xml", LOGO.as_bytes()),
        ("GET", "/DMSans.woff2") => respond(&mut s, "200 OK", "font/woff2", FONT),
        // The page asks this when its connection keeps failing: still paired, or pair again?
        ("GET", "/check") => {
            let token = query.split('&').find_map(|kv| kv.strip_prefix("t=")).unwrap_or("");
            match phone_for(token) {
                Some(_) => respond(&mut s, "200 OK", "text/plain", b"ok"),
                None => respond(&mut s, "403 Forbidden", "text/plain", b"not paired"),
            }
        }
        ("POST", "/pair") => {
            let (status, body) = pair(&req);
            respond(&mut s, status, "application/json", body.to_string().as_bytes())
        }
        _ => respond(&mut s, "404 Not Found", "text/plain", b"Not found"),
    }
}

/// A phone asks to pair, with the QR code's secret or the code from the TV.
fn pair(req: &Request) -> (&'static str, Value) {
    if !origin_ok(req, false) {
        return ("403 Forbidden", json!({ "error": "origin" }));
    }
    let ct = req.header("content-type").unwrap_or("");
    if !ct.to_ascii_lowercase().starts_with("application/json") {
        return ("415 Unsupported Media Type", json!({ "error": "content-type" }));
    }
    let ask: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
    let mut pairing = PAIRING.lock().unwrap();
    let Some(p) = pairing.as_mut() else {
        return ("403 Forbidden", json!({ "error": "closed" }));
    };
    if p.backoff_until.is_some_and(|until| Instant::now() < until) {
        return ("429 Too Many Requests", json!({ "error": "slow_down" }));
    }
    let ok = match (ask["secret"].as_str(), ask["code"].as_str()) {
        (Some(sec), _) => same(sec, &p.secret),
        (None, Some(code)) => {
            let ok = same(code.trim(), &p.code);
            if !ok {
                p.wrong += 1;
                if p.wrong >= 5 {
                    // Too many guesses: a new code on the TV.
                    p.code = random_code();
                    p.wrong = 0;
                    state::emit_main("phone-code", json!({ "code": p.code }));
                }
            }
            ok
        }
        _ => false,
    };
    if !ok {
        p.streak = p.streak.saturating_add(1);
        let shift = p.streak.saturating_sub(1).min(4);
        p.backoff_until = Some(Instant::now() + Duration::from_millis(500 << shift));
        return ("403 Forbidden", json!({ "error": "wrong" }));
    }
    // One use each: the next phone gets a fresh QR code and code.
    p.secret = random_hex(16);
    p.code = random_code();
    p.wrong = 0;
    p.streak = 0;
    p.backoff_until = None;
    drop(pairing);
    let name = phone_name(req.header("user-agent").unwrap_or(""));
    let token = random_hex(24);
    {
        let mut list = phones().lock().unwrap();
        list.push(Phone { name: name.clone(), token: token.clone(), added: now_secs() });
        // Keep the newest 10.
        let extra = list.len().saturating_sub(10);
        list.drain(..extra);
        save_phones(&list);
    }
    crate::log::line(&format!("phone remote: paired {name}"));
    state::emit_main("phone-paired", json!({ "name": name }));
    ("200 OK", json!({ "token": token, "pc": state::config().pc_name }))
}

/// A friendly name from the browser's user agent ("An iPhone", "An Android phone").
fn phone_name(ua: &str) -> String {
    let n = if ua.contains("iPad") {
        "iPad"
    } else if ua.contains("iPhone") {
        "iPhone"
    } else if ua.contains("Android") && ua.contains("Mobile") {
        "Android phone"
    } else if ua.contains("Android") {
        "Android tablet"
    } else {
        "phone"
    };
    n.to_string()
}

/// A pop-up on the TV the first time a phone connects in a while.
pub(super) fn hello(phone: &Phone) {
    let mut seen = LAST_HELLO.lock().unwrap();
    seen.retain(|(_, t)| t.elapsed() < Duration::from_secs(15 * 60));
    let fresh = !seen.iter().any(|(tok, _)| tok == &phone.token);
    seen.retain(|(tok, _)| tok != &phone.token);
    seen.push((phone.token.clone(), Instant::now()));
    drop(seen);
    if fresh {
        crate::actions::mode_toast("Phone remote connected", &format!("Your {} is controlling this PC", phone.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_user_agents() {
        assert_eq!(phone_name("Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X)"), "iPhone");
        assert_eq!(phone_name("Mozilla/5.0 (Linux; Android 15; Pixel 9) Mobile Safari"), "Android phone");
        assert_eq!(phone_name("curl/8"), "phone");
    }

    #[test]
    fn only_home_network_addresses() {
        for ok in ["192.168.1.20", "10.0.0.5", "172.20.1.1", "169.254.3.4", "127.0.0.1", "fe80::1", "fd00::2"] {
            assert!(from_home_network(ok.parse().unwrap()), "{ok}");
        }
        for bad in ["8.8.8.8", "100.64.0.1", "2001:db8::1", "172.32.0.1"] {
            assert!(!from_home_network(bad.parse().unwrap()), "{bad}");
        }
    }

    #[test]
    fn same_compares_whole_strings() {
        assert!(same("abcd", "abcd"));
        assert!(!same("abcd", "abce"));
        assert!(!same("abc", "abcd"));
    }

    #[test]
    fn codes_are_four_digits() {
        for _ in 0..50 {
            let c = random_code();
            assert_eq!(c.len(), 4);
            assert!(c.bytes().all(|b| b.is_ascii_digit()));
        }
    }
}
