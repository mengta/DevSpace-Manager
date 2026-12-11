use crate::domain::models::{DiskInfo, MigrationMethod, ToolType};

/// Recommend a migration method for `tool` onto `target_disk`.
///
/// Preference order:
/// 1. `OfficialConfig` when the tool supports it.
/// 2. `Junction` when the target is NTFS (no elevation needed).
/// 3. `Symlink` otherwise (requires admin / developer mode).
/// 4. `FileCopy` as the final fallback.
pub fn recommend(tool: ToolType, target_disk: &DiskInfo) -> MigrationMethod {
    let cap = crate::domain::scanner::tool_table::capability_for(tool);
    if let Some(cap) = &cap {
        if cap.supports_official_config {
            return MigrationMethod::OfficialConfig;
        }
    }
    let is_ntfs = target_disk.file_system.eq_ignore_ascii_case("NTFS");
    if is_ntfs {
        MigrationMethod::Junction
    } else if !target_disk.unavailable {
        MigrationMethod::Symlink
    } else {
        MigrationMethod::FileCopy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(fs: &str) -> DiskInfo {
        DiskInfo {
            drive_letter: "D".into(),
            label: String::new(),
            total_bytes: 0,
            free_bytes: 0,
            file_system: fs.into(),
            is_system: false,
            unavailable: false,
        }
    }

    // Docker only has a windows spec entry; its recommendation is undefined
    // on other platforms (the tool table filters by OS).
    #[cfg(windows)]
    #[test]
    fn docker_recommends_official_config() {
        assert_eq!(
            recommend(ToolType::Docker, &disk("NTFS")),
            MigrationMethod::OfficialConfig
        );
    }

    #[test]
    fn node_recommends_junction_on_ntfs() {
        assert_eq!(
            recommend(ToolType::Node, &disk("NTFS")),
            MigrationMethod::Junction
        );
    }

    #[test]
    fn node_recommends_symlink_on_fat32() {
        assert_eq!(
            recommend(ToolType::Node, &disk("FAT32")),
            MigrationMethod::Symlink
        );
    }
}