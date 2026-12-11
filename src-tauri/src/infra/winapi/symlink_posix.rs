use std::path::Path;

use crate::error::{AppError, AppResult};

/// Create a POSIX symbolic link (`std::os::unix::fs::symlink`). The `is_dir`
/// parameter is ignored — Unix symlinks are opaque.
pub fn create_symlink(link: &Path, target: &Path, _is_dir: bool) -> AppResult<()> {
    if link.exists() {
        let empty = std::fs::read_dir(link)
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);
        if !empty {
            return Err(AppError::FsUnsupported(format!(
                "link path exists and is not empty: {}",
                link.display()
            )));
        }
        let _ = std::fs::remove_dir(link);
    }
    if !target.exists() {
        return Err(AppError::CheckFailed(format!(
            "目标目录不存在: {}",
            target.display()
        )));
    }
    std::os::unix::fs::symlink(target, link)?;
    Ok(())
}