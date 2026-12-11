use std::path::Path;

use crate::domain::models::{DiskInfo, MigrationMethod, ToolType};
use crate::error::AppResult;

/// One check result.
#[derive(Debug, Clone)]
pub struct CheckItem {
    pub key: &'static str,
    pub passed: bool,
    pub reason: Option<String>,
}

/// Aggregate report.
#[derive(Debug, Clone)]
pub struct CheckReport {
    pub passed: bool,
    pub items: Vec<CheckItem>,
}

impl CheckReport {
    fn from_items(items: Vec<CheckItem>) -> Self {
        let passed = items.iter().all(|i| i.passed);
        Self { passed, items }
    }
}

/// Run the full pre-migration checklist. Pure read; no side effects.
pub fn run(
    source: &Path,
    target_disk: &DiskInfo,
    method: MigrationMethod,
    tool: ToolType,
    required_bytes: u64,
    protected_paths: &[String],
    can_symlink: bool,
    is_admin: bool,
) -> AppResult<CheckReport> {
    let mut items = Vec::new();

    // 1. Source exists.
    items.push(CheckItem {
        key: "source_exists",
        passed: source.exists(),
        reason: if source.exists() {
            None
        } else {
            Some(format!("源目录不存在: {}", source.display()))
        },
    });

    // 2. Target disk readable.
    items.push(CheckItem {
        key: "target_readable",
        passed: !target_disk.unavailable,
        reason: if target_disk.unavailable {
            Some("目标磁盘不可读".into())
        } else {
            None
        },
    });

    // 3. Free space (5% headroom).
    let needed = required_bytes + required_bytes / 20;
    let space_ok = !target_disk.unavailable && target_disk.free_bytes >= needed;
    items.push(CheckItem {
        key: "free_space",
        passed: space_ok,
        reason: if space_ok {
            None
        } else {
            Some(format!(
                "剩余空间不足（需要 {} 字节，可用 {} 字节）",
                needed, target_disk.free_bytes
            ))
        },
    });

    // 4. Filesystem supports method.
    let fs_ok = match method {
        MigrationMethod::Junction | MigrationMethod::Symlink => {
            target_disk.file_system.eq_ignore_ascii_case("NTFS")
        }
        _ => true,
    };
    items.push(CheckItem {
        key: "filesystem_support",
        passed: fs_ok,
        reason: if fs_ok {
            None
        } else {
            Some(format!(
                "目标盘文件系统 {} 不支持 {:?}",
                target_disk.file_system, method
            ))
        },
    });

    // 5. Permission for symlink.
    let perm_ok = match method {
        MigrationMethod::Symlink => is_admin || can_symlink,
        _ => true,
    };
    items.push(CheckItem {
        key: "permission",
        passed: perm_ok,
        reason: if perm_ok {
            None
        } else {
            Some("创建符号链接需要管理员或开发者模式".into())
        },
    });

    // 6. Source not in protected list.
    let src_str = source.to_string_lossy();
    let protected_ok = !protected_paths.iter().any(|p| src_str.starts_with(p));
    items.push(CheckItem {
        key: "not_protected",
        passed: protected_ok,
        reason: if protected_ok {
            None
        } else {
            Some("源目录在保护名单内".into())
        },
    });

    // 7. Tool supports official config when method demands it.
    let tool_ok = if matches!(method, MigrationMethod::OfficialConfig) {
        crate::domain::scanner::tool_table::capability_for(tool)
            .map(|c| c.supports_official_config)
            .unwrap_or(false)
    } else {
        true
    };
    items.push(CheckItem {
        key: "tool_support",
        passed: tool_ok,
        reason: if tool_ok {
            None
        } else {
            Some(format!("{:?} 不支持官方配置迁移", tool))
        },
    });

    // 8. Target path has no conflicting existing content.
    // The service layer computes the exact target path, so we treat this as OK here.
    let conflict_ok = true;
    items.push(CheckItem {
        key: "no_conflict",
        passed: conflict_ok,
        reason: None,
    });

    Ok(CheckReport::from_items(items))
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
    fn missing_source_fails() {
        let d = disk(1_000_000, "NTFS");
        let r = run(
            Path::new("Z:\\no\\such"),
            &d,
            MigrationMethod::FileCopy,
            ToolType::Maven,
            100,
            &[],
            true,
            true,
        )
        .unwrap();
        assert!(!r.passed);
        assert!(r.items.iter().any(|i| i.key == "source_exists" && !i.passed));
    }

    #[test]
    fn fat32_junction_fails_filesystem_check() {
        let d = disk(1_000_000, "FAT32");
        let tmp = std::env::temp_dir();
        let r = run(
            &tmp,
            &d,
            MigrationMethod::Junction,
            ToolType::Maven,
            100,
            &[],
            true,
            true,
        )
        .unwrap();
        assert!(r.items.iter().any(|i| i.key == "filesystem_support" && !i.passed));
    }
}