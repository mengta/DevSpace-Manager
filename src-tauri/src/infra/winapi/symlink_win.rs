use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{CreateSymbolicLinkW, SYMBOLIC_LINK_FLAG_DIRECTORY};

use crate::error::{AppError, AppResult};

/// Create a symbolic link. For directories `is_dir` must be true.
///
/// Requires either administrator privileges or Windows Developer Mode enabled.
/// Returns `AppError::PermissionDenied` when the OS rejects the call with an
/// access-denied error.
pub fn create_symlink(link: &Path, target: &Path, is_dir: bool) -> AppResult<()> {
    if link.exists() {
        return Err(AppError::FsUnsupported(format!(
            "link path already exists: {}",
            link.display()
        )));
    }
    let link_w = wide(link);
    let target_w = wide(target);
    let flags = if is_dir {
        SYMBOLIC_LINK_FLAG_DIRECTORY
    } else {
        windows::Win32::Storage::FileSystem::SYMBOLIC_LINK_FLAGS(0)
    };
    let ok = unsafe {
        CreateSymbolicLinkW(
            PCWSTR(link_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            flags,
        )
    };
    if ok.as_bool() {
        Ok(())
    } else {
        Err(AppError::PermissionDenied(format!(
            "CreateSymbolicLinkW failed for {} -> {} (developer mode or admin required)",
            link.display(),
            target.display()
        )))
    }
}

/// Test whether the current process can create a symlink by attempting a
/// throwaway link in the temp dir. Cleans up after itself.
pub fn can_create_symlink() -> bool {
    let dir = std::env::temp_dir().join("devspace_symlink_probe");
    let _ = std::fs::create_dir_all(&dir);
    let target = dir.join("target_dir");
    let _ = std::fs::create_dir_all(&target);
    let link = dir.join("link_probe");
    let _ = std::fs::remove_dir_all(&link);
    let res = create_symlink(&link, &target, true).is_ok();
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symlink_probe_does_not_panic() {
        let _ = can_create_symlink();
    }
}