use crate::domain::models::DiskInfo;
use crate::error::AppResult;

/// Enumerate mounted filesystems via `df -P -k` (portable on Linux/macOS).
pub fn list_disks() -> AppResult<Vec<DiskInfo>> {
    let out = crate::infra::winapi::quiet::command("df")
        .args(["-P", "-k"])
        .output()
        .map_err(|e| crate::error::AppError::IoError(format!("df failed: {}", e)))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut disks = Vec::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        // Filesystem 1024-blocks Used Available Capacity Mounted-on
        if cols.len() < 6 {
            continue;
        }
        let fs_name = cols[0].to_string();
        let mount = cols[5].to_string();
        // Skip pseudo filesystems and boot partitions.
        if fs_name.starts_with("tmpfs")
            || fs_name.starts_with("devfs")
            || fs_name.starts_with("loop")
            || fs_name.starts_with("map ")
            || mount == "/boot"
        {
            continue;
        }
        let total_kb: u64 = cols[1].parse().unwrap_or(0);
        let avail_kb: u64 = cols[3].parse().unwrap_or(0);
        if total_kb == 0 {
            continue;
        }
        disks.push(DiskInfo {
            drive_letter: mount.clone(),
            label: mount,
            total_bytes: total_kb * 1024,
            free_bytes: avail_kb * 1024,
            file_system: fs_name,
            is_system: false,
            unavailable: false,
        });
    }
    Ok(disks)
}

/// Unix filesystems are not NTFS; the symlink strategy works everywhere.
pub fn is_ntfs(_drive: &str) -> bool {
    false
}