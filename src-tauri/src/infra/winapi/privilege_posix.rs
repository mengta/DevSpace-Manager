use crate::domain::models::AdminStatus;
use crate::error::{AppError, AppResult};

/// On Unix there is no UAC gate: symlinks work for any user, so the UI reports
/// full capability. Root detection is not needed for the current features.
pub fn check_admin() -> AdminStatus {
    AdminStatus {
        is_admin: true,
        can_symlink: true,
    }
}

/// Unix builds do not self-elevate; re-launching as admin is a Windows-only
/// flow.
pub fn restart_as_admin() -> AppResult<()> {
    Err(AppError::FsUnsupported("Unix 构建不支持自动提权".into()))
}