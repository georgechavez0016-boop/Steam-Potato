//! "Wake from controller" check: which devices are allowed to wake the PC.
//! Built-in Bluetooth usually can't wake a sleeping PC; a USB dongle or a
//! wired pad can, if the device and the BIOS allow it.

use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Localized "NONE" strings returned by `powercfg /devicequery` when no
/// devices match.
const NONE_WORDS: &[&str] = &[
    "none", "keine", "aucun", "aucune", "ninguno", "ninguna", "nessuno",
    "nenhum", "nenhuma", "geen", "brak", "ingen", "ei mitään", "yok",
    "нет", "なし", "无", "無", "없음",
];

#[derive(Clone, Debug, Serialize)]
pub struct WakeReport {
    /// Devices Windows will let wake the PC right now.
    pub armed: Vec<String>,
    /// Devices that could wake it if turned on in Device Manager.
    pub programmable: Vec<String>,
}

fn is_none_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    NONE_WORDS.iter().any(|&w| lower == w)
}

fn query(arg: &str) -> Vec<String> {
    let Ok(out) = Command::new("powercfg")
        .args(["/devicequery", arg])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let items: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !is_none_line(l))
        .collect();
    // A single all-uppercase word (e.g. an unlisted localized "NONE") is not a device name.
    if items.len() == 1 && items[0].chars().all(|c| c.is_alphabetic() && c.is_uppercase()) {
        return Vec::new();
    }
    items
}

pub fn report() -> WakeReport {
    WakeReport {
        armed: query("wake_armed"),
        programmable: query("wake_programmable"),
    }
}
