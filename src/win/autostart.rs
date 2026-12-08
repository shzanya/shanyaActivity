use std::io;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};

use super::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "shanyaActivity";
const LEGACY_VALUE_NAME: &str = "WinActivityTracker";
pub const MINIMIZED_FLAG: &str = "--minimized";

struct RunKey(HKEY);

impl RunKey {
    fn open() -> io::Result<Self> {
        let mut key: HKEY = null_mut();
        let status = unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key)
        };
        if status == ERROR_SUCCESS { Ok(Self(key)) } else { Err(io::Error::from_raw_os_error(status as i32)) }
    }
}

impl Drop for RunKey {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

pub fn is_enabled() -> bool {
    let Ok(key) = RunKey::open() else { return false };
    let status =
        unsafe { RegQueryValueExW(key.0, wide(VALUE_NAME).as_ptr(), null_mut(), null_mut(), null_mut(), null_mut()) };
    status == ERROR_SUCCESS
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let key = RunKey::open()?;
    unsafe { RegDeleteValueW(key.0, wide(LEGACY_VALUE_NAME).as_ptr()) };
    let name = wide(VALUE_NAME);
    let status = if enabled {
        let exe = std::env::current_exe()?;
        let command = wide(&format!("\"{}\" {MINIMIZED_FLAG}", exe.display()));
        unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, REG_SZ, command.as_ptr().cast(), (command.len() * 2) as u32) }
    } else {
        unsafe { RegDeleteValueW(key.0, name.as_ptr()) }
    };
    if status == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(status as i32)) }
}
