//! Network and internet status via Windows NetworkListManager (COM) and the
//! adapter registry MediaSubType (no child processes).

use serde::Serialize;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD};

const NET_CLASS_GUID: &str = "{4D36E972-E325-11CE-BFC1-08002BE10318}";
const MEDIA_SUBTYPE_WIFI: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NetStatus {
    pub state: &'static str,
    pub kind: &'static str,
    pub name: String,
}

impl NetStatus {
    pub fn offline() -> Self {
        Self { state: "offline", kind: "none", name: String::new() }
    }
}

impl Default for NetStatus {
    fn default() -> Self {
        Self::offline()
    }
}

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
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

/// Query current network connectivity, adapter kind, and display name.
pub fn status() -> NetStatus {
    let _com = ComGuard::init();
    unsafe { query().unwrap_or_else(|_| NetStatus::offline()) }
}

unsafe fn query() -> windows::core::Result<NetStatus> {
    let nlm: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?;
    let conns = nlm.GetNetworkConnections()?;
    let mut fallback: Option<NetStatus> = None;

    loop {
        let mut one: [Option<INetworkConnection>; 1] = [None];
        let mut got = 0u32;
        if conns.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
            break;
        }
        let Some(conn) = &one[0] else { continue };
        let Ok(c) = conn.GetConnectivity() else { continue };
        let Some(state) = classify_connectivity(c.0) else { continue };

        let kind = conn
            .GetAdapterId()
            .ok()
            .and_then(|g| media_sub_type(&format_guid(&g)))
            .map(classify_media_subtype)
            .unwrap_or("ethernet");
        let raw_name = conn
            .GetNetwork()
            .and_then(|n| n.GetName())
            .map(|b| b.to_string())
            .unwrap_or_default();
        let entry = NetStatus { state, kind, name: format_name(kind, &raw_name) };

        if state == "online" {
            return Ok(entry);
        }
        if fallback.is_none() {
            fallback = Some(entry);
        }
    }

    Ok(fallback.unwrap_or_else(NetStatus::offline))
}

fn media_sub_type(guid: &str) -> Option<u32> {
    let subkey = format!("SYSTEM\\CurrentControlSet\\Control\\Network\\{NET_CLASS_GUID}\\{guid}\\Connection");
    let mut val = 0u32;
    let mut len = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(HSTRING::from(subkey).as_ptr()),
            PCWSTR(HSTRING::from("MediaSubType").as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut len),
        )
        .is_ok()
    };
    ok.then_some(val)
}

fn classify_connectivity(flags: i32) -> Option<&'static str> {
    if flags == NLM_CONNECTIVITY_DISCONNECTED.0 {
        return None;
    }
    let internet = NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0;
    Some(if (flags & internet) != 0 { "online" } else { "no_internet" })
}

fn classify_media_subtype(subtype: u32) -> &'static str {
    if subtype == MEDIA_SUBTYPE_WIFI { "wifi" } else { "ethernet" }
}

fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

fn is_generic_network_name(name: &str) -> bool {
    if name.eq_ignore_ascii_case("network") {
        return true;
    }
    let Some(rest) = name.get(..8).filter(|p| p.eq_ignore_ascii_case("network ")).and_then(|_| name.get(8..)) else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn format_name(kind: &str, raw: &str) -> String {
    let trimmed = raw.trim();
    match kind {
        "wifi" => {
            if trimmed.is_empty() { "Wi-Fi".into() } else { trimmed.into() }
        }
        "ethernet" => {
            if trimmed.is_empty() || is_generic_network_name(trimmed) {
                "Ethernet".into()
            } else {
                trimmed.into()
            }
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connectivity_classification() {
        assert_eq!(classify_connectivity(NLM_CONNECTIVITY_DISCONNECTED.0), None);
        assert_eq!(classify_connectivity(NLM_CONNECTIVITY_IPV4_LOCALNETWORK.0), Some("no_internet"));
        assert_eq!(classify_connectivity(NLM_CONNECTIVITY_IPV4_INTERNET.0), Some("online"));
        assert_eq!(classify_connectivity(NLM_CONNECTIVITY_IPV6_INTERNET.0), Some("online"));
        assert_eq!(
            classify_connectivity(NLM_CONNECTIVITY_IPV4_LOCALNETWORK.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0),
            Some("online")
        );
    }

    #[test]
    fn media_subtype_classification() {
        assert_eq!(classify_media_subtype(2), "wifi");
        assert_eq!(classify_media_subtype(0), "ethernet");
        assert_eq!(classify_media_subtype(1), "ethernet");
    }

    #[test]
    fn guid_formatting() {
        let g = GUID::from_u128(0x4d36e972_e325_11ce_bfc1_08002be10318);
        assert_eq!(format_guid(&g), "{4D36E972-E325-11CE-BFC1-08002BE10318}");
    }

    #[test]
    fn name_formatting() {
        assert_eq!(format_name("wifi", "HomeWiFi"), "HomeWiFi");
        assert_eq!(format_name("wifi", "  "), "Wi-Fi");
        assert_eq!(format_name("ethernet", ""), "Ethernet");
        assert_eq!(format_name("ethernet", "Network"), "Ethernet");
        assert_eq!(format_name("ethernet", "Network 2"), "Ethernet");
        assert_eq!(format_name("ethernet", "network 14"), "Ethernet");
        assert_eq!(format_name("ethernet", "LivingRoomLAN"), "LivingRoomLAN");
        assert_eq!(format_name("ethernet", "Network Lab"), "Network Lab");
        assert_eq!(format_name("none", "anything"), "");
    }
}
