//! Starting with Windows. A sign-in Task Scheduler task starts us right away;
//! Windows holds back apps in the Run key for a while after sign-in, which
//! left the menu missing for the first part of the boot. If the task can't be
//! The Run key (through the autostart plugin) stays on as a backup; if both
//! start us, the single-instance guard turns the second start into "show menu".

use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
// A name of its own: George's older "Steam Potato Launcher" app managed a task
// called "Steam Potato" and removed ours during a restart.
const TASK_NAME: &str = "Steamed Potato menu at sign-in";
// What this app made before it was renamed (preview 35 and earlier).
const OLD_TASK_NAME: &str = "Steam Potato menu at sign-in";
const OLD_RUN_VALUE: &str = "Steam Potato";
// The preview zips shipped it as "Steam Potato.exe"; a cargo build names it steam-potato.exe.
const OLD_EXES: [&str; 2] = ["steam potato.exe", "steam-potato.exe"];
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Points the sign-in task at this copy of the exe. Returns true if it's in place.
pub fn register_logon_task() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let xml = task_xml(&xml_escape(&exe.to_string_lossy()), &xml_escape(&user));
    let path = std::env::temp_dir().join("steamed-potato-task.xml");
    // Task Scheduler reads UTF-16 with a byte-order mark most reliably.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(|u| u.to_le_bytes()));
    if std::fs::write(&path, bytes).is_err() {
        return false;
    }
    let out = Command::new("schtasks")
        .args(["/Create", "/TN", TASK_NAME, "/XML"])
        .arg(&path)
        .arg("/F")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::fs::remove_file(&path);
    match out {
        Ok(o) if o.status.success() => true,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            crate::log::line(&format!("startup task not made: {}", err.trim()));
            false
        }
        Err(e) => {
            crate::log::line(&format!("startup task not made: {e}"));
            false
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Runs at this user's sign-in with no delay, on battery too, never stopped,
/// at normal priority (Task Scheduler's default 7 is below normal).
fn task_xml(exe: &str, user: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Opens the Steamed Potato menu when you sign in.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>--startup</Arguments></Exec></Actions>
</Task>"#
    )
}

/// Removes the sign-in task and Run value that this app made under its old
/// name, but only when they start our old exe ("Steam Potato.exe" or steam-potato.exe). The
/// separate "Steam Potato Launcher" app and its entries are never touched.
pub fn remove_old_name_entries() {
    if let Some(xml) = run_quiet("schtasks", &["/Query", "/TN", OLD_TASK_NAME, "/XML"]) {
        if starts_old_exe(&xml) && run_quiet("schtasks", &["/Delete", "/TN", OLD_TASK_NAME, "/F"]).is_some() {
            crate::log::line("rename: removed the old sign-in task");
        }
    }
    if let Some(out) = run_quiet("reg", &["query", RUN_KEY, "/v", OLD_RUN_VALUE]) {
        if starts_old_exe(&out) && run_quiet("reg", &["delete", RUN_KEY, "/v", OLD_RUN_VALUE, "/f"]).is_some() {
            crate::log::line("rename: removed the old Run value");
        }
    }
}

/// True if the text names our old exe as a whole file name (after a backslash),
/// so "Steam Potato Launcher.exe" or "my-steam-potato.exe" don't count.
fn starts_old_exe(text: &str) -> bool {
    let lower = text.replace('\0', "").to_lowercase();
    OLD_EXES.iter().any(|exe| lower.contains(&format!("\\{exe}")))
}

/// Runs a console tool with no window; Some(stdout) if it succeeded.
fn run_quiet(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
