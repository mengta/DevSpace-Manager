use std::path::Path;

use crate::domain::models::{DiskInfo, ManagedDirectory, MigrationMethod};
use crate::error::AppResult;

/// Decide whether `dir` can be migrated to `target_disk` using `method`,
/// considering free space, protection list, filesystem support, and whether the
/// source is currently held by a process. Pure read operation.
pub fn check_migratable(
    dir: &mut ManagedDirectory,
    target_disk: &DiskInfo,
    method: MigrationMethod,
    protected_paths: &[String],
    require_occupancy_check: bool,
) -> AppResult<()> {
    let mut reason: Option<String> = None;

    // 1. Protection list.
    if protected_paths.iter().any(|p| dir.path.starts_with(p)) {
        reason = Some("目录在保护名单内".into());
    }

    // 2. Target free space (need at least the source size + 5% headroom).
    if reason.is_none() {
        let needed = dir.size_bytes + dir.size_bytes / 20;
        if target_disk.unavailable {
            reason = Some("目标磁盘不可读".into());
        } else if target_disk.free_bytes < needed {
            reason = Some(format!(
                "目标磁盘剩余空间不足（需要 {} 字节，可用 {} 字节）",
                needed, target_disk.free_bytes
            ));
        }
    }

    // 3. Filesystem support for the chosen method.
    if reason.is_none() {
        if matches!(method, MigrationMethod::Junction)
            && !target_disk.file_system.eq_ignore_ascii_case("NTFS")
        {
            reason = Some("目标盘文件系统不支持 NTFS Junction".into());
        }
        if matches!(method, MigrationMethod::Symlink)
            && !target_disk.file_system.eq_ignore_ascii_case("NTFS")
        {
            reason = Some("目标盘文件系统不支持符号链接".into());
        }
    }

    // 4. Occupancy check (optional, since it touches the Restart Manager).
    if reason.is_none() && require_occupancy_check {
        let path = Path::new(&dir.path);
        if path.exists() {
            let holders = crate::infra::winapi::process::list_holders(path)?;
            if !holders.is_empty() {
                reason = Some(format!("目录被 {} 个进程占用", holders.len()));
            }
        }
    }

    match reason {
        Some(r) => {
            dir.migratable = false;
            dir.not_migratable_reason = Some(r);
        }
        None => {
            dir.migratable = true;
            dir.not_migratable_reason = None;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(free: u64, fs: &str) -> DiskInfo {
        DiskInfo {
            drive_letter: "D".into(),
            label: String::new(),
            total_bytes: 1_000_000_000,
            free_bytes: free,
            file_system: fs.into(),
            is_system: false,
            unavailable: false,
        }
    }

    #[test]
    fn protected_path_blocks_migration() {
        let mut dir = ManagedDirectory {
            id: "x".into(),
            tool: crate::domain::models::ToolType::Maven,
            dir_type: crate::domain::models::DirType::Cache,
            path: "C:\\Windows\\System32".into(),
            size_bytes: 100,
            installed: true,
            migratable: true,
            not_migratable_reason: None,
            migrated_to: None,
            config_key: None,
            drive_letter: None,
            scan_status: crate::domain::models::ScanStatus::Completed,
            resolve_source: crate::domain::models::ResolveSource::Inferred,
        };
        let d = disk(1_000_000, "NTFS");
        check_migratable(&mut dir, &d, MigrationMethod::Junction, &["C:\\Windows".into()], false).unwrap();
        assert!(!dir.migratable);
        assert!(dir.not_migratable_reason.unwrap().contains("保护名单"));
    }

    #[test]
    fn fat32_blocks_junction() {
        let mut dir = ManagedDirectory {
            id: "x".into(),
            tool: crate::domain::models::ToolType::Maven,
            dir_type: crate::domain::models::DirType::Cache,
            path: "D:\\cache".into(),
            size_bytes: 100,
            installed: true,
            migratable: true,
            not_migratable_reason: None,
            migrated_to: None,
            config_key: None,
            drive_letter: None,
            scan_status: crate::domain::models::ScanStatus::Completed,
            resolve_source: crate::domain::models::ResolveSource::Inferred,
        };
        let d = disk(1_000_000, "FAT32");
        check_migratable(&mut dir, &d, MigrationMethod::Junction, &[], false).unwrap();
        assert!(!dir.migratable);
    }
}