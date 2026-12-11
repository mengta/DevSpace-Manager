use std::path::Path;
use walkdir::WalkDir;

use crate::error::AppResult;

/// A discovered file/directory entry.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub relative_path: String,
    pub size: u64,
    pub is_dir: bool,
}

/// Recursively walk `root`, returning all entries. `exclude` patterns are
/// matched as substring filters against the absolute path.
pub fn walk(root: &Path, exclude: &[String]) -> AppResult<Vec<FileEntry>> {
    let mut entries = Vec::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        let path = entry.path();
        let abs = path.to_string_lossy().to_string();
        if exclude.iter().any(|pat| abs.contains(pat)) {
            continue;
        }
        let relative_path = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let is_dir = entry.file_type().is_dir();
        let size = if is_dir {
            0
        } else {
            entry.metadata().map(|m| m.len()).unwrap_or(0)
        };
        entries.push(FileEntry {
            path: abs,
            relative_path,
            size,
            is_dir,
        });
    }
    Ok(entries)
}

/// Count files and total bytes under `root` (excluding directories).
pub fn count_and_size(root: &Path) -> AppResult<(u64, u64)> {
    let mut total: u64 = 0;
    let mut count: u64 = 0;
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        if entry.file_type().is_file() {
            count += 1;
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    Ok((count, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_and_size_empty_dir() {
        let dir = std::env::temp_dir().join("devspace_walk_test_empty");
        std::fs::create_dir_all(&dir).ok();
        let (count, size) = count_and_size(&dir).unwrap();
        assert_eq!(count, 0);
        assert_eq!(size, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}