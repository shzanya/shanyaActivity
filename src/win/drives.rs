use std::ptr::null_mut;

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};

use super::{from_wide, wide};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

#[derive(Clone, Debug)]
pub struct Drive {
    pub root: String,
    pub letter: String,
    pub label: String,
    pub removable: bool,
    pub used: u64,
    pub total: u64,
}

pub fn list() -> Vec<Drive> {
    let mut buf = [0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    buf[..len.min(buf.len())]
        .split(|&c| c == 0)
        .filter(|root| !root.is_empty())
        .filter_map(|root| describe(&String::from_utf16_lossy(root)))
        .collect()
}

fn describe(root: &str) -> Option<Drive> {
    let root_w = wide(root);
    let kind = unsafe { GetDriveTypeW(root_w.as_ptr()) };
    if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
        return None;
    }
    let (mut free, mut total) = (0u64, 0u64);
    if unsafe { GetDiskFreeSpaceExW(root_w.as_ptr(), null_mut(), &mut total, &mut free) } == 0 || total == 0 {
        return None;
    }
    let mut label = [0u16; 128];
    unsafe {
        GetVolumeInformationW(
            root_w.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    Some(Drive {
        root: root.to_owned(),
        letter: root.trim_end_matches('\\').to_owned(),
        label: from_wide(&label),
        removable: kind == DRIVE_REMOVABLE,
        used: total.saturating_sub(free),
        total,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn lists_the_system_drive() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        assert!(super::list().iter().any(|d| d.letter.eq_ignore_ascii_case(&system) && d.total > 0));
    }
}
