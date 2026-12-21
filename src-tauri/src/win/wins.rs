//! Open windows: listing them for the Windows tab, switching, closing and
//! force-closing, and finding out what is in front (Now Playing).

use super::icons;
use serde::Serialize;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Serialize)]
pub struct WinInfo {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub exe: String,
    pub icon: String,
    pub tint: String,
}

fn our_pid() -> u32 {
    std::process::id()
}

unsafe fn title_of(h: HWND) -> String {
    let len = GetWindowTextLengthW(h);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n as usize])
}

pub fn exe_of(pid: u32) -> String {
    unsafe {
        let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(proc);
        if ok {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

unsafe fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    pid
}

/// A window a person would think of as "an open app".
unsafe fn is_app_window(h: HWND) -> bool {
    if !IsWindowVisible(h).as_bool() || !GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid() {
        return false;
    }
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
        return false;
    }
    // Hidden UWP frames and windows on other virtual desktops are "cloaked".
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 {
        return false;
    }
    let title = title_of(h);
    if title.is_empty() || title == "Program Manager" {
        return false;
    }
    pid_of(h) != our_pid()
}

unsafe fn info(h: HWND) -> WinInfo {
    let pid = pid_of(h);
    let exe = exe_of(pid);
    let ic = if exe.is_empty() { icons::Icon::default() } else { icons::for_path(&exe) };
    WinInfo { hwnd: h.0 as isize, pid, title: title_of(h), exe, icon: ic.png, tint: ic.tint }
}

/// Open app windows, front-most first.
pub fn list() -> Vec<WinInfo> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let v = &mut *(l.0 as *mut Vec<HWND>);
            if is_app_window(h) {
                v.push(h);
            }
            TRUE
        }))
        .unwrap_or(TRUE)
    }
    let mut hs: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
        hs.into_iter().map(|h| info(h)).collect()
    }
}

/// The app in front, unless it is us, the desktop or the taskbar.
pub fn foreground() -> Option<WinInfo> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || !is_app_window(h) {
            return None;
        }
        Some(info(h))
    }
}

/// The first app window whose title contains `needle`.
pub fn find_title(needle: &str) -> Option<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (needle, out) = &mut *(l.0 as *mut (&str, Option<HWND>));
            if IsWindowVisible(h).as_bool() && title_of(h).contains(*needle) {
                *out = Some(h);
                return FALSE;
            }
            TRUE
        }))
        .unwrap_or(TRUE)
    }
    let mut ctx: (&str, Option<HWND>) = (needle, None);
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.1
}

pub fn is_foreground(h: HWND) -> bool {
    unsafe { GetForegroundWindow() == h }
}

pub fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}

/// Bring a window to the front. Windows only lets the app that last had input
/// take focus, so tap Alt first (the usual trick) to be allowed to.
/// Bring a window to the front. True once Windows reports it in front.
pub fn focus(h: HWND) -> bool {
    unsafe {
        let alt = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: VK_MENU, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 },
            },
        };
        SendInput(&[alt(false), alt(true)], std::mem::size_of::<INPUT>() as i32);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        for _ in 0..10 {
            let fg = GetForegroundWindow();
            if fg == h || GetAncestor(fg, GA_ROOTOWNER) == h {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        false
    }
}

/// Stronger than `focus`, for when a full-screen game won't let go: borrow
/// the foreground thread's input state, raise the window topmost for a moment,
/// and take focus. True once the window is in front.
pub fn force_focus(h: HWND) -> bool {
    // Go straight to the strong route: trying the gentle one first and
    // waiting on it left keyboard focus 0.5 to 2.7 s behind the picture.
    unsafe {
        let alt = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: VK_MENU, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 },
            },
        };
        SendInput(&[alt(false), alt(true)], std::mem::size_of::<INPUT>() as i32);
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        let _ = SetActiveWindow(h);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(h));
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
        for _ in 0..10 {
            if GetForegroundWindow() == h {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    if focus(h) {
        return true;
    }
    // Last resort: Windows nearly always lets a window that is being
    // restored from minimized come to the front.
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let _ = ShowWindow(h, SW_RESTORE);
        let _ = SetForegroundWindow(h);
        for _ in 0..10 {
            if GetForegroundWindow() == h {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    false
}

/// The window in front, as a handle.
pub fn foreground_hwnd() -> Option<HWND> {
    let h = unsafe { GetForegroundWindow() };
    (!h.0.is_null()).then_some(h)
}

/// For the log: the program and title of whatever window is in front, ours included.
pub fn foreground_label() -> String {
    let Some(h) = foreground_hwnd() else { return "nothing".into() };
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let exe = exe_of(pid);
        let exe = exe.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        format!("{exe} '{}'", title_of(h))
    }
}

pub fn is_visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}

pub fn is_front(h: HWND) -> bool {
    unsafe { GetForegroundWindow() == h }
}

/// Hide a window straight through Win32, for when the normal route didn't.
/// Show a window straight through Win32. The toolkit skips a show when it
/// believes the window is already visible, which is wrong after force_hide.
pub fn force_show(h: HWND) {
    // Async: posts the change instead of waiting on the window's own thread,
    // so a busy main thread can't stall the caller.
    unsafe {
        let _ = ShowWindowAsync(h, SW_SHOW);
    }
}

pub fn force_hide(h: HWND) {
    unsafe {
        let _ = ShowWindowAsync(h, SW_HIDE);
    }
}

pub fn minimize(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
    }
}

/// Ask politely, as if the user clicked the X.
pub fn close(h: HWND) {
    unsafe {
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// End the process outright, for a frozen game.
pub fn kill(pid: u32) -> bool {
    if pid == 0 || pid == our_pid() {
        return false;
    }
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let ok = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        ok
    }
}

/// Force-close the process behind a window we listed earlier, but only if it
/// is still that program: the window still belongs to `pid`, or (for a game
/// whose window is already gone) `pid` still runs `exe`. Windows reuses
/// process numbers, so a bare number could by now be some other program.
pub fn kill_checked(pid: u32, h: isize, exe: &str) -> bool {
    let window_matches = is_alive(h) && unsafe { pid_of(hwnd(h)) } == pid;
    let exe_matches = !exe.is_empty() && exe_of(pid).eq_ignore_ascii_case(exe);
    if !window_matches && !exe_matches {
        crate::log::line(&format!("kill: pid {pid} is no longer that program, left alone"));
        return false;
    }
    kill(pid)
}

/// Seconds since the process started, or 0 if unknown.
pub fn started_secs_ago(pid: u32) -> u64 {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ok = GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u).is_ok();
        let _ = CloseHandle(p);
        if !ok {
            return 0;
        }
        let created = ((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64;
        // FILETIME counts 100 ns steps since 1601; Unix time starts 11644473600 s later.
        let created_unix = (created / 10_000_000).saturating_sub(11_644_473_600);
        if created_unix == 0 {
            return 0;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        now.saturating_sub(created_unix)
    }
}

/// Windows' own shell pieces (Start, Search, notification and input panels),
/// which are never the app you were using. File Explorer windows still count.
pub fn is_shell(exe: &str) -> bool {
    const SHELL: [&str; 7] = [
        "searchhost.exe", "searchapp.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe",
        "textinputhost.exe", "lockapp.exe", "shellhost.exe",
    ];
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_ascii_lowercase();
    SHELL.contains(&name.as_str())
}

/// The PC is locked (or the sign-in screen is up): nothing can come to the front.
pub fn session_locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    unsafe {
        // While locked the input desktop is Winlogon's, which we can't open.
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(0x0100)) {
            Ok(d) => {
                let _ = CloseDesktop(d);
            }
            Err(_) => return true,
        }
        // The lock screen picture before sign-in is LockApp on the normal desktop.
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        exe_of(pid).to_ascii_lowercase().ends_with("lockapp.exe")
    }
}

pub fn is_alive(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}

/// Our own visible top-level windows, with their title and class, for
/// finding whatever is left on screen when the menu should be hidden.
pub fn own_visible() -> Vec<(HWND, String, String)> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let v = &mut *(l.0 as *mut Vec<HWND>);
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == our_pid() && IsWindowVisible(h).as_bool() {
                v.push(h);
            }
            TRUE
        }))
        .unwrap_or(TRUE)
    }
    let mut hs: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
        hs.into_iter()
            .map(|h| {
                let mut class = [0u16; 128];
                let n = GetClassNameW(h, &mut class);
                (h, title_of(h), String::from_utf16_lossy(&class[..n.max(0) as usize]))
            })
            .collect()
    }
}

/// Milliseconds the PC has spent asleep or hibernating since it started.
/// Windows keeps one clock that counts sleep (tick count) and one that
/// doesn't (unbiased interrupt time); the difference is the time asleep.
/// Clock changes and busy threads can't move it.
pub fn slept_ms() -> u64 {
    unsafe {
        let ticks = windows::Win32::System::SystemInformation::GetTickCount64();
        let mut unbiased = 0u64;
        let _ = windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut unbiased);
        ticks.saturating_sub(unbiased / 10_000)
    }
}
