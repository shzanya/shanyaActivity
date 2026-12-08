use std::ptr::null;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow};

use super::{OwnedHandle, wide};

pub struct InstanceGuard(#[allow(dead_code)] OwnedHandle);

pub fn acquire(name: &str, window_title: &str) -> Option<InstanceGuard> {
    let mutex = unsafe { CreateMutexW(null(), 0, wide(&format!("Local\\{name}")).as_ptr()) };
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let guard = OwnedHandle::new(mutex).map(InstanceGuard);
    if !already_running {
        return guard;
    }
    unsafe {
        let hwnd = FindWindowW(null(), wide(window_title).as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    None
}
