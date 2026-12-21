//! Phone remote: a small web page served on the home network. A phone scans
//! the QR code on the TV, the page opens in its browser (nothing to install),
//! and its trackpad, keyboard and buttons drive this PC over a WebSocket.
//!
//! Security, in short: pairing only works while the Phone card is open on the
//! TV. The QR code carries a one-time secret; typing the address by hand asks
//! for a 4-digit code, which changes after each pairing and after 5 wrong
//! tries. A paired phone keeps a random token (in phones.json) and every
//! WebSocket must show it. Remove paired phones on the card drops them all.
//! It's plain HTTP on the home network, like most TV remotes.

use crate::state;
use crate::win::{audio, inject};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const FIRST_PORT: u16 = 47800;
const MAX_CONNECTIONS: usize = 24;

static PORT: AtomicU16 = AtomicU16::new(0);
static OPEN_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);
/// Bumped when paired phones are removed, so open connections close.
static GENERATION: AtomicU64 = AtomicU64::new(0);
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
}

#[derive(Clone, Serialize, Deserialize)]
struct Phone {
    name: String,
    token: String,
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
    let _ = std::fs::create_dir_all(crate::config::dir());
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(phones_path(), s);
    }
}

fn phone_for(token: &str) -> Option<Phone> {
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
    let _ = getrandom::fill(&mut buf);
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
    let p = PORT.load(Ordering::Relaxed);
    if p != 0 {
        return Ok(p);
    }
    let mut last_err = String::new();
    for port in FIRST_PORT..FIRST_PORT + 10 {
        match TcpListener::bind(("0.0.0.0", port)) {
            Ok(l) => {
                PORT.store(port, Ordering::Relaxed);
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
    *PAIRING.lock().unwrap() = Some(Pairing { secret: secret.clone(), code: code.clone(), wrong: 0 });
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

pub fn close_pairing() {
    *PAIRING.lock().unwrap() = None;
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

// ---------- HTTP ----------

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

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn read_request(s: &mut TcpStream) -> Option<Request> {
    s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        let n = s.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 16 * 1024 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect();
    let mut body = buf[head_end + 4..].to_vec();
    let len: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    if len > 4096 {
        return None;
    }
    while body.len() < len {
        let n = s.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some(Request { method, path, headers, body })
}

fn respond(s: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body)
}

const PAGE: &str = include_str!("../phone/index.html");
const STYLE: &str = include_str!("../phone/phone.css");
const SCRIPT: &str = include_str!("../phone/phone.js");
const LOGO: &str = include_str!("../../ui/logo-small.svg");
const FONT: &[u8] = include_bytes!("../../ui/fonts/DMSans.woff2");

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
    let ask: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
    let mut pairing = PAIRING.lock().unwrap();
    let Some(p) = pairing.as_mut() else {
        return ("403 Forbidden", json!({ "error": "closed" }));
    };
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
        return ("403 Forbidden", json!({ "error": "wrong" }));
    }
    // One use each: the next phone gets a fresh QR code and code.
    p.secret = random_hex(16);
    p.code = random_code();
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

// ---------- WebSocket ----------

fn websocket(mut s: TcpStream, req: &Request, query: &str) -> std::io::Result<()> {
    let token = query.split('&').find_map(|kv| kv.strip_prefix("t=")).unwrap_or("");
    let Some(phone) = phone_for(token) else {
        return respond(&mut s, "403 Forbidden", "text/plain", b"Not paired");
    };
    // Only our own page may open it (not some other site this phone has open).
    let host = req.header("host").unwrap_or("");
    let origin = req.header("origin").unwrap_or("");
    if origin.strip_prefix("http://") != Some(host) {
        return respond(&mut s, "403 Forbidden", "text/plain", b"Wrong origin");
    }
    let Some(key) = req.header("sec-websocket-key") else {
        return respond(&mut s, "400 Bad Request", "text/plain", b"Not a WebSocket");
    };
    let accept = {
        use base64::Engine;
        let mut h = sha1_smol::Sha1::new();
        h.update(key.as_bytes());
        h.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
        base64::engine::general_purpose::STANDARD.encode(h.digest().bytes())
    };
    s.write_all(
        format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n")
            .as_bytes(),
    )?;
    // The page pings every 10 s; a phone that went to sleep drops after 30.
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    let generation = GENERATION.load(Ordering::Relaxed);
    hello(&phone);
    send_text(&mut s, &json!({ "t": "hello", "pc": state::config().pc_name, "vol": audio::get_volume() }).to_string())?;
    loop {
        let Some((op, data)) = read_frame(&mut s)? else { return Ok(()) };
        if GENERATION.load(Ordering::Relaxed) != generation || phone_for(token).is_none() {
            let _ = send_frame(&mut s, 8, &[]);
            return Ok(());
        }
        match op {
            1 => {
                let msg: Value = serde_json::from_slice(&data).unwrap_or(Value::Null);
                if let Some(reply) = act(&msg) {
                    send_text(&mut s, &reply.to_string())?;
                }
            }
            8 => {
                let _ = send_frame(&mut s, 8, &[]);
                return Ok(());
            }
            9 => send_frame(&mut s, 10, &data)?,
            _ => {}
        }
    }
}

/// A pop-up on the TV the first time a phone connects in a while.
fn hello(phone: &Phone) {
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

/// One frame from the phone: (opcode, unmasked payload), or None at end of stream.
fn read_frame(s: &mut TcpStream) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut h = [0u8; 2];
    if s.read_exact(&mut h).is_err() {
        return Ok(None);
    }
    let op = h[0] & 0x0F;
    let masked = h[1] & 0x80 != 0;
    let mut len = (h[1] & 0x7F) as u64;
    if len == 126 {
        let mut b = [0u8; 2];
        s.read_exact(&mut b)?;
        len = u16::from_be_bytes(b) as u64;
    } else if len == 127 {
        let mut b = [0u8; 8];
        s.read_exact(&mut b)?;
        len = u64::from_be_bytes(b);
    }
    // Our messages are tiny; anything big isn't from our page. Browsers always mask.
    if len > 16 * 1024 || !masked {
        return Ok(None);
    }
    let mut mask = [0u8; 4];
    s.read_exact(&mut mask)?;
    let mut data = vec![0u8; len as usize];
    s.read_exact(&mut data)?;
    for (i, b) in data.iter_mut().enumerate() {
        *b ^= mask[i % 4];
    }
    Ok(Some((op, data)))
}

fn send_frame(s: &mut TcpStream, op: u8, data: &[u8]) -> std::io::Result<()> {
    let mut f = vec![0x80 | op];
    if data.len() < 126 {
        f.push(data.len() as u8);
    } else {
        f.push(126);
        f.extend_from_slice(&(data.len() as u16).to_be_bytes());
    }
    f.extend_from_slice(data);
    s.write_all(&f)
}

fn send_text(s: &mut TcpStream, text: &str) -> std::io::Result<()> {
    send_frame(s, 1, text.as_bytes())
}

// ---------- What the phone asks for ----------

/// Do one message from the phone. Some answer with the new volume.
fn act(msg: &Value) -> Option<Value> {
    let num = |k: &str| msg[k].as_f64().unwrap_or(0.0);
    match msg["t"].as_str()? {
        "move" => {
            let (dx, dy) = (num("dx").clamp(-400.0, 400.0), num("dy").clamp(-400.0, 400.0));
            inject::mouse_move(dx.round() as i32, dy.round() as i32);
        }
        "scroll" => {
            let (dx, dy) = (num("dx").clamp(-1200.0, 1200.0), num("dy").clamp(-1200.0, 1200.0));
            if dy != 0.0 {
                inject::mouse_wheel(dy.round() as i32);
            }
            if dx != 0.0 {
                inject::mouse_hwheel(dx.round() as i32);
            }
        }
        "button" => inject::mouse_button(msg["b"].as_str() != Some("right"), msg["down"].as_bool().unwrap_or(false)),
        "click" => {
            let left = msg["b"].as_str() != Some("right");
            inject::mouse_button(left, true);
            inject::mouse_button(left, false);
        }
        "text" => {
            let text: String = msg["s"].as_str()?.chars().filter(|c| !c.is_control()).take(500).collect();
            if !text.is_empty() {
                crate::actions::osk_type(&text);
            }
        }
        "key" => key(msg["k"].as_str()?),
        "pad" => crate::input::remote_press(msg["b"].as_str()?),
        "media" => {
            let vk = match msg["k"].as_str()? {
                "play" => inject::VK_MEDIA_PLAY_PAUSE,
                "next" => inject::VK_MEDIA_NEXT,
                "prev" => inject::VK_MEDIA_PREV,
                _ => return None,
            };
            inject::key(vk);
        }
        "volume" => {
            let v = audio::set_volume(num("v").clamp(0.0, 100.0).round() as u32);
            return Some(json!({ "t": "vol", "vol": v }));
        }
        "mute" => {
            let now = audio::get_volume().map(|v| v.muted).unwrap_or(false);
            return Some(json!({ "t": "vol", "vol": audio::set_mute(!now) }));
        }
        "getvol" => return Some(json!({ "t": "vol", "vol": audio::get_volume() })),
        _ => {}
    }
    None
}

/// The keys and shortcuts the phone's key row can send. Typing goes through
/// the same path as the on-screen keyboard, so it also works in the Discord panel.
fn key(name: &str) {
    use inject::*;
    const VK_F4: u16 = 0x73;
    const VK_C: u16 = 0x43;
    const VK_V: u16 = 0x56;
    const VK_Z: u16 = 0x5A;
    const VK_A: u16 = 0x41;
    match name {
        "backspace" | "enter" | "newline" | "tab" | "left" | "right" | "escape" => crate::actions::osk_key(name),
        "up" => inject::key(VK_UP),
        "down" => inject::key(VK_DOWN),
        "win" => inject::key(VK_LWIN),
        "alt-tab" => chord(&[VK_MENU], VK_TAB),
        "alt-f4" => chord(&[VK_MENU], VK_F4),
        "copy" => chord(&[VK_CONTROL], VK_C),
        "paste" => chord(&[VK_CONTROL], VK_V),
        "undo" => chord(&[VK_CONTROL], VK_Z),
        "select-all" => chord(&[VK_CONTROL], VK_A),
        _ => {}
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
