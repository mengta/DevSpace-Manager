use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;

use crate::domain::models::ToolType;

/// Result summary of a cleanup run.
#[derive(Debug, Clone, Serialize)]
pub struct CleanupReport {
    pub mode: String,
    pub removed_files: u64,
    pub removed_bytes: u64,
    pub output: String,
}

/// Resolve the cache directories of a tool from the spec (env override wins).
/// Only entries for the current OS are considered.
pub(crate) fn cache_dirs(tool: ToolType) -> Vec<PathBuf> {
    let name = format!("{:?}", tool);
    let os = crate::domain::scanner::specs::current_os();
    crate::domain::scanner::specs::load()
        .tools
        .into_iter()
        .find(|s| s.tool == name && s.os == os)
        .map(|s| {
            s.dirs
                .iter()
                .filter(|d| d.dir_type == "Cache")
                .filter_map(|d| resolve_spec_dir(&d.path, d.env_override.as_deref()))
                .collect()
        })
        .unwrap_or_default()
}

/// Expand a spec dir template: env override wins, else expand %VAR%.
pub(crate) fn resolve_spec_dir(path: &str, env_override: Option<&str>) -> Option<PathBuf> {
    if let Some(var) = env_override {
        if let Ok(val) = std::env::var(var) {
            if !val.is_empty() {
                return Some(PathBuf::from(val));
            }
        }
    }
    Some(PathBuf::from(expand_vars(path)))
}

/// Expand %VAR% placeholders using the process environment.
pub(crate) fn expand_vars(path: &str) -> String {
    let mut out = path.to_string();
    for part in path.split('%').skip(1).step_by(2) {
        if let Ok(val) = std::env::var(part) {
            out = out.replace(&format!("%{}%", part), &val);
        }
    }
    out
}

/// Delete files older than `max_age_days` under `dir`, then prune emptied
/// sub-directories (the root itself is kept).
pub(crate) fn delete_stale_in(dir: &Path, max_age_days: u32) -> (u64, u64) {
    let cutoff = SystemTime::now() - Duration::from_secs(max_age_days as u64 * 86400);
    let walker =
        walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_map(|e| e.ok());
    let mut stale: Vec<PathBuf> = Vec::new();
    let mut removed_files = 0u64;
    let mut removed_bytes = 0u64;
    for entry in walker {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff {
                        removed_bytes += meta.len();
                        removed_files += 1;
                        stale.push(entry.path().to_path_buf());
                    }
                }
            }
        }
    }
    for p in &stale {
        let _ = std::fs::remove_file(p);
    }
    // Prune empty directories bottom-up (never the root).
    let mut dirs: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.path().to_path_buf())
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for p in dirs {
        if p != dir {
            let _ = std::fs::remove_dir(&p); // only succeeds when empty
        }
    }
    (removed_files, removed_bytes)
}

/// Delete EVERY file under `dir` regardless of age, then prune emptied
/// sub-directories. The root directory itself is always kept so tools that
/// still reference the path keep working. Files locked by a running process
/// are skipped (a partial clear is safe). Returns (files, bytes).
pub(crate) fn clear_dir_contents(dir: &Path) -> (u64, u64) {
    let walker =
        walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_map(|e| e.ok());
    let mut candidates: Vec<(PathBuf, u64)> = Vec::new();
    for entry in walker {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                candidates.push((entry.path().to_path_buf(), meta.len()));
            }
        }
    }
    let mut removed_files = 0u64;
    let mut removed_bytes = 0u64;
    for (p, size) in &candidates {
        // Files locked by a running process fail here and are skipped —
        // a partial clear is safe.
        if std::fs::remove_file(p).is_ok() {
            removed_files += 1;
            removed_bytes += size;
        }
    }
    // Prune empty directories bottom-up (never the root).
    let mut dirs: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.path().to_path_buf())
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for p in dirs {
        if p != dir {
            let _ = std::fs::remove_dir(&p); // only succeeds when empty
        }
    }
    (removed_files, removed_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_stale_removes_old_keeps_fresh_and_root() {
        let dir = std::env::temp_dir().join("devspace_cleanup_test");
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();

        // A 40-day-old file (stale) and a brand-new one (kept).
        let old = sub.join("old.bin");
        let fresh = dir.join("fresh.bin");
        std::fs::write(&old, vec![b'a'; 4096]).unwrap();
        std::fs::write(&fresh, b"keep").unwrap();
        // set_modified needs a write handle, not a read-only one.
        let f = std::fs::OpenOptions::new().write(true).open(&old).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(40 * 86400))
            .unwrap();
        drop(f);

        let (files, bytes) = delete_stale_in(&dir, 30);
        assert_eq!(files, 1, "only the stale file is removed");
        assert_eq!(bytes, 4096);
        assert!(!old.exists(), "stale file must be gone");
        assert!(fresh.exists(), "fresh file must be kept");
        assert!(dir.exists(), "root must never be pruned");
        assert!(!sub.exists(), "emptied sub-directory must be pruned");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_tool_rejects_tools_without_policy() {
        // Node declares no cleanup policies in the built-in spec.
        let err =
            crate::domain::scanner::specs::cleanup_tool(ToolType::Node)
                .expect_err("tools without a cleanup policy must fail");
        assert!(err.to_string().contains("未配置清理策略"));
    }

    #[test]
    fn clear_dir_contents_wipes_files_keeps_root() {
        let dir = std::env::temp_dir().join("devspace_clear_test");
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("sub\\deep");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.txt"), vec![b'x'; 100]).unwrap();
        std::fs::write(sub.join("b.txt"), vec![b'y'; 200]).unwrap();

        let (files, bytes) = clear_dir_contents(&dir);
        assert_eq!(files, 2, "every file is removed");
        assert_eq!(bytes, 300);
        assert!(dir.exists(), "root must be kept");
        assert!(!dir.join("a.txt").exists());
        assert!(!sub.join("b.txt").exists());
        assert!(!sub.exists(), "emptied sub-dirs must be pruned");

        let _ = std::fs::remove_dir_all(&dir);
    }
}