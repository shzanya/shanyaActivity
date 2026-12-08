use std::collections::BTreeSet;

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindow,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows_sys::core::BOOL;

use super::from_wide;
use super::processes::{image_path, open};

const UWP_FRAME: &str = "ApplicationFrameWindow";
const SHELL_CLASSES: [&str; 5] =
    ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"];

pub fn foreground_process_path() -> Option<String> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    image_path(&open(app_pid(hwnd)?)?)
}

pub fn windowed_pids() -> Vec<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = unsafe { &mut *(lparam as *mut BTreeSet<u32>) };
        if is_app_window(hwnd)
            && let Some(pid) = app_pid(hwnd)
        {
            pids.insert(pid);
        }
        1
    }

    let mut pids = BTreeSet::new();
    unsafe { EnumWindows(Some(visit), (&raw mut pids) as LPARAM) };
    pids.into_iter().collect()
}

pub fn idle_seconds() -> u64 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)) / 1000
}

fn is_app_window(hwnd: HWND) -> bool {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() || GetWindowTextLengthW(hwnd) == 0 {
            return false;
        }
        if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        cloaked == 0 && !SHELL_CLASSES.contains(&class_name(hwnd).as_str())
    }
}

fn app_pid(hwnd: HWND) -> Option<u32> {
    let pid = window_pid(hwnd);
    if class_name(hwnd) == UWP_FRAME {
        return uwp_child_pid(hwnd, pid).or(Some(pid));
    }
    (pid != 0).then_some(pid)
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    from_wide(&buf[..len.max(0) as usize])
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn uwp_child_pid(hwnd: HWND, host_pid: u32) -> Option<u32> {
    struct Search {
        host: u32,
        found: Option<u32>,
    }

    unsafe extern "system" fn visit(child: HWND, lparam: LPARAM) -> BOOL {
        let search = unsafe { &mut *(lparam as *mut Search) };
        let pid = window_pid(child);
        if pid != 0 && pid != search.host {
            search.found = Some(pid);
            return 0;
        }
        1
    }

    let mut search = Search { host: host_pid, found: None };
    unsafe { EnumChildWindows(hwnd, Some(visit), (&raw mut search) as LPARAM) };
    search.found
}
