use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::wide;

pub fn open(target: &str) {
    let target = wide(target);
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub fn search_online(query: &str) {
    let encoded: String = query
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
            b' ' => "+".to_owned(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    open(&format!("https://www.google.com/search?q={encoded}"));
}

pub fn show_properties(file: &Path) {
    let verb = wide("properties");
    let path = wide(&file.to_string_lossy());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_INVOKEIDLIST,
        lpVerb: verb.as_ptr(),
        lpFile: path.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { ShellExecuteExW(&mut info) };
}

pub fn reveal_in_explorer(file: &Path) {
    let args = wide(&format!("/select,\"{}\"", file.display()));
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide("explorer.exe").as_ptr(),
            args.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

pub fn style_frameless_window(hwnd: isize, border_rgb: [u8; 3]) {
    let hwnd = hwnd as HWND;
    let corner = DWMWCP_ROUND;
    let dark: i32 = 1;
    let [r, g, b] = border_rgb;
    let colorref = u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16);
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corner).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR as u32, (&raw const colorref).cast(), 4);
    }
}
