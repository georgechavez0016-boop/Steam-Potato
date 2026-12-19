//! Sleep, restart and shut down.

use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn sleep() -> bool {
    // Sleep (not hibernate), let apps object, keep wake events on.
    unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) }
}

fn shutdown(flag: &str) -> bool {
    Command::new("shutdown").args([flag, "/t", "0"]).creation_flags(CREATE_NO_WINDOW).spawn().is_ok()
}

pub fn restart() -> bool {
    shutdown("/r")
}

pub fn shut_down() -> bool {
    shutdown("/s")
}

/// Run a console tool without flashing a window, returning its output.
pub fn run_quiet(exe: &str, args: &[&str]) -> String {
    Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}
