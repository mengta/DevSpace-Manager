use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetLogicalDrives, GetVolumeInformationW,
};

use crate::domain::models::DiskInfo;
use crate::error::{AppError, AppResult};

/// Enumerate all fixed/removable volumes visible to the system.
///
/// Returns one `DiskInfo` per drive letter. Unreadable drives are marked
/// `unavailable: true` rather than erroring, so the UI can still render them.
pub fn list_disks() -> AppResult<Vec<DiskInfo>> {
    let mut disks = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(AppError::IoError("GetLogicalDrives returned 0".into()));
    }
    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{}:\\", letter);
        let disk = probe_disk(letter, &root);
        disks.push(disk);
    }
    Ok(disks)
}

fn probe_disk(letter: char, root: &str) -> DiskInfo {
    let root_path = PathBuf::from(root);
    let is_system = letter == 'C';
    if !root_path.exists() {
        return DiskInfo {
            drive_letter: format!("{}:", letter),
            label: String::new(),
            total_bytes: 0,
            free_bytes: 0,
            file_system: String::new(),
            is_system,
            unavailable: true,
        };
    }
    let (total, free, fs, label) = query_volume(root);
    DiskInfo {
        drive_letter: format!("{}:", letter),
        label,
        total_bytes: total,
        free_bytes: free,
        file_system: fs,
        is_system,
        unavailable: false,
    }
}

fn query_volume(root: &str) -> (u64, u64, String, String) {
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let pcwstr = PCWSTR(wide.as_ptr());

    let mut free_caller: u64 = 0;
    let mut total: u64 = 0;
    let mut free_total: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            pcwstr,
            Some(&mut free_caller),
            Some(&mut total),
            Some(&mut free_total),
        )
    };
    if ok.is_err() {
        return (0, 0, String::new(), String::new());
    }

    let mut name_buf = [0u16; 256];
    let mut fs_buf = [0u16; 32];
    let ok2 = unsafe {
        GetVolumeInformationW(
            pcwstr,
            Some(&mut name_buf),
            None,
            None,
            None,
            Some(&mut fs_buf),
        )
    };
    let label = if ok2.is_ok() {
        from_wide(&name_buf)
    } else {
        String::new()
    };
    let fs = if ok2.is_ok() {
        from_wide(&fs_buf)
    } else {
        String::new()
    };
    (total, free_total, fs, label)
}

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Best-effort check whether a path lives on an NTFS volume.
pub fn is_ntfs(drive_letter: &str) -> bool {
    let root = format!("{}\\", drive_letter);
    let disks = list_disks().unwrap_or_default();
    disks
        .into_iter()
        .find(|d| d.drive_letter.eq_ignore_ascii_case(drive_letter))
        .map(|d| d.file_system.eq_ignore_ascii_case("NTFS"))
        .unwrap_or(false)
}

#[allow(unused)]
fn _bool_ok(b: BOOL) -> bool {
    b.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_disks_returns_at_least_c() {
        // On a normal Windows dev machine C: must be present.
        let disks = list_disks().unwrap();
        assert!(disks.iter().any(|d| d.drive_letter == "C:"));
    }
}