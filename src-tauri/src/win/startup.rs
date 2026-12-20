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
const TASK_NAME: &str = "Steam Potato menu at sign-in";

/// Points the sign-in task at this copy of the exe. Returns true if it's in place.
pub fn register_logon_task() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let xml = task_xml(&xml_escape(&exe.to_string_lossy()), &xml_escape(&user));
    let path = std::env::temp_dir().join("steam-potato-task.xml");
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
  <RegistrationInfo><Description>Opens the Steam Potato menu when you sign in.</Description></RegistrationInfo>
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
