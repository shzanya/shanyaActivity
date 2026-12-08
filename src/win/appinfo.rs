use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    ReleaseDC,
};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::UI::Shell::{ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

use super::{from_wide, wide};

pub struct IconImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn display_name(path: &str) -> String {
    version_string(path, "FileDescription")
        .or_else(|| version_string(path, "ProductName"))
        .unwrap_or_else(|| pretty_stem(path))
}

pub fn icon_rgba(path: &str) -> Option<IconImage> {
    let path_w = wide(path);
    unsafe {
        let mut icon: HICON = null_mut();
        ExtractIconExW(path_w.as_ptr(), 0, &mut icon, null_mut(), 1);
        if icon.is_null() {
            let mut info: SHFILEINFOW = std::mem::zeroed();
            SHGetFileInfoW(
                path_w.as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            icon = info.hIcon;
        }
        if icon.is_null() {
            return None;
        }
        let image = icon_to_rgba(icon);
        DestroyIcon(icon);
        image
    }
}

fn version_string(path: &str, key: &str) -> Option<String> {
    let path_w = wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(path_w.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        if GetFileVersionInfoW(path_w.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
            return None;
        }

        let (lang, codepage) = query(&block, "\\VarFileInfo\\Translation")
            .filter(|(_, len)| *len >= 4)
            .map(|(ptr, _)| {
                let pair = ptr.cast::<u16>();
                (*pair, *pair.add(1))
            })
            .unwrap_or((0x0409, 0x04B0));

        let (ptr, len) = query(&block, &format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\{key}"))?;
        let text = from_wide(std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize));
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

unsafe fn query(block: &[u8], sub_block: &str) -> Option<(*const c_void, u32)> {
    let sub_w = wide(sub_block);
    let mut ptr: *mut c_void = null_mut();
    let mut len = 0u32;
    let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), sub_w.as_ptr(), &mut ptr, &mut len) };
    (ok != 0 && !ptr.is_null()).then_some((ptr.cast_const(), len))
}

fn pretty_stem(path: &str) -> String {
    let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or(path);
    stem.split(['-', '_', '.', ' '])
        .filter(|w| !w.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

unsafe fn icon_to_rgba(icon: HICON) -> Option<IconImage> {
    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let image = unsafe { bitmap_to_rgba(info.hbmColor) };
    unsafe {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
    }
    image
}

unsafe fn bitmap_to_rgba(bitmap: HBITMAP) -> Option<IconImage> {
    if bitmap.is_null() {
        return None;
    }
    let mut bm: BITMAP = unsafe { std::mem::zeroed() };
    if unsafe { GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&raw mut bm).cast()) } == 0 {
        return None;
    }
    let (width, height) = (bm.bmWidth as usize, bm.bmHeight as usize);

    let mut header: BITMAPINFO = unsafe { std::mem::zeroed() };
    header.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: bm.bmWidth,
        biHeight: -bm.bmHeight,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..unsafe { std::mem::zeroed() }
    };

    let mut pixels = vec![0u8; width * height * 4];
    let rows = unsafe {
        let dc = GetDC(null_mut());
        let rows = GetDIBits(dc, bitmap, 0, height as u32, pixels.as_mut_ptr().cast(), &mut header, DIB_RGB_COLORS);
        ReleaseDC(null_mut(), dc);
        rows
    };
    if rows == 0 {
        return None;
    }

    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        if !has_alpha {
            px[3] = 255;
        }
    }
    Some(IconImage { width, height, rgba: pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_stem_capitalises_words() {
        assert_eq!(pretty_stem(r"C:\Games\my-game_x64.exe"), "My Game X64");
    }

    #[test]
    fn reads_version_info_of_system_binary() {
        let notepad = format!("{}\\System32\\notepad.exe", std::env::var("WINDIR").unwrap());
        assert!(!display_name(&notepad).is_empty());
        assert!(icon_rgba(&notepad).is_some());
    }
}
