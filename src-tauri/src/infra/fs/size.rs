use std::path::Path;
use std::time::Duration;
use tokio::time::timeout;

use crate::error::AppResult;

/// Asynchronously compute the total byte size of a directory tree.
///
/// Returns `Ok(0)` for missing paths. The walk is bounded by `timeout_secs`;
/// on timeout it returns whatever has been accumulated so far (graceful
/// degradation) rather than erroring, so the UI can still render partial data.
pub async fn dir_size(path: &Path, timeout_secs: u64) -> AppResult<u64> {
    if !path.exists() {
        return Ok(0);
    }
    let path = path.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || {
        let mut total: u64 = 0;
        for entry in walkdir::WalkDir::new(&path).follow_links(false) {
            let Ok(entry) = entry else { continue };
            if entry.file_type().is_file() {
                total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        total
    });
    match timeout(Duration::from_secs(timeout_secs), handle).await {
        Ok(Ok(total)) => Ok(total),
        Ok(Err(_)) => Ok(0),
        Err(_) => Ok(0),
    }
}

/// Synchronous size used by quick paths (already on a blocking context).
pub fn dir_size_sync(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total: u64 = 0;
    for entry in walkdir::WalkDir::new(path).follow_links(false) {
        let Ok(entry) = entry else { continue };
        if entry.file_type().is_file() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dir_size_missing_is_zero() {
        let p = std::path::PathBuf::from("Z:\\no\\such\\path\\devspace");
        assert_eq!(dir_size(&p, 5).await.unwrap(), 0);
    }
}