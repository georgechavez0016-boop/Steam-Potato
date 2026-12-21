//! App icons from the Windows shell, as PNG data URLs, with a tint colour
//! picked from the icon so tiles match the app.

use base64::Engine;
use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::UI::Shell::*;

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Icon {
    /// `data:image/png;base64,...`, or empty when none was found.
    pub png: String,
    /// A dark tint based on the icon's main colour, e.g. `#1E2A3A`.
    pub tint: String,
}

static CACHE: Mutex<Option<HashMap<String, Icon>>> = Mutex::new(None);

/// Icon for a file, folder, .lnk, or `shell:AppsFolder\...` path. Cached.
pub fn for_path(path: &str) -> Icon {
    if let Some(hit) = CACHE.lock().unwrap().get_or_insert_with(HashMap::new).get(path) {
        return hit.clone();
    }
    if let Some(icon) = unsafe { load(path, 256) } {
        CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(path.to_string(), icon.clone());
        return icon;
    }
    Icon::default()
}

/// A smaller icon that isn't kept in the cache, for long lists like the app picker.
pub fn uncached(path: &str, size: i32) -> Icon {
    unsafe { load(path, size) }.unwrap_or_default()
}

unsafe fn load(path: &str, size: i32) -> Option<Icon> {
    let _com = ComGuard::init();
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(HSTRING::from(path).as_ptr()), None).ok()?;
    let hbmp = item.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
    let out = bitmap_to_icon(hbmp);
    let _ = DeleteObject(hbmp.into());
    out
}

unsafe fn bitmap_to_icon(hbmp: HBITMAP) -> Option<Icon> {
    let mut bm = BITMAP::default();
    if GetObjectW(hbmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
        return None;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight);
    if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    let dc = GetDC(None);
    if dc.is_invalid() {
        return None;
    }
    let rows = GetDIBits(dc, hbmp, 0, h as u32, Some(bgra.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if rows == 0 {
        return None;
    }
    // BGRA (premultiplied) to RGBA.
    let mut rgba = Vec::with_capacity(bgra.len());
    let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
    for px in bgra.chunks_exact(4) {
        let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
        let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255) / a as u32).min(255) as u8 };
        let (r, g, b) = (un(r), un(g), un(b));
        rgba.extend_from_slice(&[r, g, b, a]);
        // Weight saturated, opaque pixels so the tint follows the logo, not white or grey.
        let max = r.max(g).max(b) as i32;
        let min = r.min(g).min(b) as i32;
        let sat = (max - min) as u64;
        if a > 200 && sat > 40 {
            sr += r as u64 * sat;
            sg += g as u64 * sat;
            sb += b as u64 * sat;
            n += sat;
        }
    }
    let tint = if n > 0 { dark_tint((sr / n) as u8, (sg / n) as u8, (sb / n) as u8) } else { "#1F2733".to_string() };
    Some(Icon { png: encode_png(&rgba, w as u32, h as u32)?, tint })
}

/// Blend the colour into the panel colour so white text stays readable on it.
fn dark_tint(r: u8, g: u8, b: u8) -> String {
    let mix = |c: u8, base: u8| ((c as u32 * 28 + base as u32 * 72) / 100) as u8;
    format!("#{:02X}{:02X}{:02X}", mix(r, 0x16), mix(g, 0x1C), mix(b, 0x25))
}

pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Option<String> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(rgba).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(buf)))
}
