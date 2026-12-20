//! "Wake from controller" check: which devices are allowed to wake the PC.
//! Built-in Bluetooth usually can't wake a sleeping PC; a USB dongle or a
//! wired pad can, if the device and the BIOS allow it.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct WakeReport {
    /// Devices Windows will let wake the PC right now.
    pub armed: Vec<String>,
    /// Devices that could wake it if turned on in Device Manager.
    pub programmable: Vec<String>,
}

fn lines(out: String) -> Vec<String> {
    out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && l != "NONE").collect()
}

pub fn report() -> WakeReport {
    WakeReport {
        armed: lines(super::power::run_quiet("powercfg", &["/devicequery", "wake_armed"])),
        programmable: lines(super::power::run_quiet("powercfg", &["/devicequery", "wake_programmable"])),
    }
}
