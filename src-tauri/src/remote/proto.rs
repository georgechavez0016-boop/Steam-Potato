//! HTTP request parsing, WebSocket framing, and phone action dispatch.

use super::{hello, phone_for, GENERATION};
use crate::state;
use crate::win::{audio, inject};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub(super) struct Request {
    pub(super) method: String,
    pub(super) path: String,
    headers: Vec<(String, String)>,
    pub(super) body: Vec<u8>,
}

impl Request {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn read_with_deadline(s: &mut TcpStream, buf: &mut [u8], deadline: Instant) -> Option<usize> {
    let left = deadline.checked_duration_since(Instant::now())?;
    if left.is_zero() {
        return None;
    }
    s.set_read_timeout(Some(left)).ok()?;
    let n = s.read(buf).ok()?;
    (n > 0).then_some(n)
}

pub(super) fn read_request(s: &mut TcpStream) -> Option<Request> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        let n = read_with_deadline(s, &mut chunk, deadline)?;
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
        let n = read_with_deadline(s, &mut chunk, deadline)?;
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some(Request { method, path, headers, body })
}

pub(super) fn respond(s: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body)
}

/// Check that `Origin` (when present, or always if `required`) matches `http://{host}`
/// with a non-empty `Host` header, blocking cross-site requests from other tabs.
pub(super) fn origin_ok(req: &Request, required: bool) -> bool {
    let host = req.header("host").unwrap_or("");
    if host.is_empty() {
        return false;
    }
    match req.header("origin") {
        Some(origin) => origin.strip_prefix("http://").is_some_and(|o| o.eq_ignore_ascii_case(host)),
        None => !required,
    }
}

// ---------- WebSocket ----------

/// Releases held mouse buttons if a phone drops off Wi-Fi mid-drag.
struct ReleaseButtons(u8);
impl Drop for ReleaseButtons {
    fn drop(&mut self) {
        if self.0 != 0 {
            inject::release_mouse_buttons();
        }
    }
}

pub(super) fn websocket(mut s: TcpStream, req: &Request, query: &str) -> std::io::Result<()> {
    let token = query.split('&').find_map(|kv| kv.strip_prefix("t=")).unwrap_or("");
    let Some(phone) = phone_for(token) else {
        return respond(&mut s, "403 Forbidden", "text/plain", b"Not paired");
    };
    // Only our own page may open it (not some other site this phone has open).
    if !origin_ok(req, true) {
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
    let mut held = ReleaseButtons(0);
    loop {
        let Some((op, data)) = read_frame(&mut s)? else { return Ok(()) };
        if GENERATION.load(Ordering::Relaxed) != generation || phone_for(token).is_none() {
            let _ = send_frame(&mut s, 8, &[]);
            return Ok(());
        }
        match op {
            1 => {
                let msg: Value = serde_json::from_slice(&data).unwrap_or(Value::Null);
                if msg["t"].as_str() == Some("button") {
                    let bit = if msg["b"].as_str() != Some("right") { 1 } else { 2 };
                    if msg["down"].as_bool().unwrap_or(false) {
                        held.0 |= bit;
                    } else {
                        held.0 &= !bit;
                    }
                }
                if let Some(reply) = act(&msg) {
                    send_text(&mut s, &reply.to_string())?;
                }
            }
            8 => {
                let _ = send_frame(&mut s, 8, &[]);
                return Ok(());
            }
            9 => send_frame(&mut s, 10, &data[..data.len().min(125)])?,
            _ => {}
        }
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
    if data.len() > u16::MAX as usize {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "frame too large"));
    }
    let mut f = Vec::with_capacity(4 + data.len());
    f.push(0x80 | op);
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
    fn origin_validation_blocks_empty_host_and_mismatch() {
        let req = |headers: &[(&str, &str)]| Request {
            method: "GET".into(),
            path: "/ws".into(),
            headers: headers.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            body: Vec::new(),
        };
        assert!(origin_ok(&req(&[("Host", "192.168.1.5:47800"), ("Origin", "http://192.168.1.5:47800")]), true));
        assert!(!origin_ok(&req(&[("Origin", "http://")]), true));
        assert!(!origin_ok(&req(&[("Host", ""), ("Origin", "http://")]), true));
        assert!(!origin_ok(&req(&[("Host", "192.168.1.5:47800"), ("Origin", "http://evil.com")]), false));
        assert!(origin_ok(&req(&[("Host", "192.168.1.5:47800")]), false));
        assert!(!origin_ok(&req(&[("Host", "192.168.1.5:47800")]), true));
    }
}
