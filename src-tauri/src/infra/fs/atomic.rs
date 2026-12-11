use std::path::{Path, PathBuf};
use tokio::fs;

use crate::error::AppResult;

/// Atomically write bytes to `path` via a temp file + rename.
///
/// Writes to `<path>.tmp-<pid>` then renames over the target. On Windows the
/// rename replaces the destination atomically when both are on the same volume.
pub async fn write_atomic(path: &Path, content: &[u8]) -> AppResult<()> {
    let tmp = tmp_path(path);
    fs::write(&tmp, content).await?;
    fs::rename(&tmp, path).await?;
    Ok(())
}

/// Atomically write a UTF-8 string.
pub async fn write_atomic_text(path: &Path, text: &str) -> AppResult<()> {
    write_atomic(path, text.as_bytes()).await
}

/// Atomically write pretty JSON.
pub async fn write_atomic_json<T: serde::Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let text = serde_json::to_string_pretty(value)?;
    write_atomic_text(path, &text).await
}

fn tmp_path(path: &Path) -> PathBuf {
    let pid = std::process::id();
    let mut buf = path.as_os_str().to_os_string();
    buf.push(format!(".tmp-{}", pid));
    PathBuf::from(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn atomic_write_roundtrip() {
        let dir = std::env::temp_dir().join("devspace_atomic_test");
        fs::create_dir_all(&dir).await.ok();
        let path = dir.join("atom.txt");
        write_atomic_text(&path, "hello").await.unwrap();
        let read = fs::read_to_string(&path).await.unwrap();
        assert_eq!(read, "hello");
        let _ = fs::remove_dir_all(&dir).await;
    }
}