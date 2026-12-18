use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::domain::models::ToolType;
use crate::error::{AppError, AppResult};

/// Safety guard chain for destructive directory operations (T1-04).
pub mod guard;

/// Built-in whitelist registry for shell cleanup actions and probe commands.
pub mod actions;

/// Read-only cleanup preview (T2-04, R2-01).
pub mod preview;

/// Batch cleanup executor (T2-05, R2-03).
pub mod execute;

/// Result summary of a cleanup run.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct CleanupReport {
    pub mode: String,
    pub removed_files: u64,
    pub removed_bytes: u64,
    /// Files that failed to delete (R1-12); failures never inflate removals.
    #[serde(default)]
    pub failed_files: u64,
    pub output: String,
    /// True when the before/after byte diff went negative — an external
    /// process changed the directory during the cleanup (Q7: no locks, just
    /// flag it).
    #[serde(default)]
    pub external_interference: bool,
    /// Byte measurement taken before a shell cleanup ran (R2-02); `None`
    /// when the action has no measurement source (docker prune, D2).
    #[serde(default)]
    pub measured_before_bytes: Option<u64>,
    /// Byte measurement taken after a shell cleanup ran.
    #[serde(default)]
    pub measured_after_bytes: Option<u64>,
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

/// Result of a delete operation: counts reflect ONLY what actually got
/// removed — failures are counted in `failed_files`, never pre-accumulated
/// (R1-12, NFR-04).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeleteOutcome {
    pub removed_files: u64,
    pub removed_bytes: u64,
    pub failed_files: u64,
}

/// Remove a junction/symlink ROOT itself (never its contents). Used by
/// `dir_clear` when the target of a DeleteAndLink migration is the link —
/// deleting the link keeps the real data on the target disk intact and the
/// tool simply recreates a plain directory on next write (AC9).
///
/// Returns the link-removal outcome; `Ok(false)` means the path is not a
/// link root (caller should proceed with a normal clear).
pub(crate) fn remove_link_root(dir: &Path) -> AppResult<bool> {
    if !crate::infra::fs::size::is_symlink_root(dir) {
        return Ok(false);
    }
    std::fs::remove_dir(dir)
        .map(|_| true)
        .map_err(|e| AppError::PermissionDenied(format!("移除链接失败: {e}")))
}

/// Delete files older than `max_age_days` under `dir`, then prune emptied
/// sub-directories (the root itself is kept). Counts are recorded only after
/// a deletion succeeds; failures keep the file and count as `failed_files`.
pub(crate) fn delete_stale_in(dir: &Path, max_age_days: u32) -> DeleteOutcome {
    if crate::infra::fs::size::is_symlink_root(dir) {
        // Same link-root defense as clear_dir_contents (see above).
        return DeleteOutcome::default();
    }
    let cutoff = SystemTime::now() - Duration::from_secs(max_age_days as u64 * 86400);
    let walker =
        walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_map(|e| e.ok());
    let mut stale: Vec<(PathBuf, u64)> = Vec::new();
    for entry in walker {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff {
                        stale.push((entry.path().to_path_buf(), meta.len()));
                    }
                }
            }
        }
    }
    let mut outcome = DeleteOutcome::default();
    for (p, size) in &stale {
        match std::fs::remove_file(p) {
            Ok(()) => {
                outcome.removed_files += 1;
                outcome.removed_bytes += size;
            }
            Err(_) => {
                // Read-only attr / held by a process / permission denied:
                // the file stays and the failure is counted, not skipped
                // silently (R1-12).
                outcome.failed_files += 1;
            }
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
    outcome
}

/// Delete EVERY file under `dir` regardless of age, then prune emptied
/// sub-directories. The root directory itself is always kept so tools that
/// still reference the path keep working. Files locked by a running process
/// are skipped and counted as failures (a partial clear is safe).
///
/// Defensive: if `dir` itself is a junction/symlink the function refuses to
/// touch anything (walkdir always follows the ROOT entry — recursing into a
/// link would wipe the REAL migration target). Callers handle link roots via
/// [`remove_link_root`] BEFORE deciding to clear contents.
pub(crate) fn clear_dir_contents(dir: &Path) -> DeleteOutcome {
    if crate::infra::fs::size::is_symlink_root(dir) {
        return DeleteOutcome::default();
    }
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
    let mut outcome = DeleteOutcome::default();
    for (p, size) in &candidates {
        // Files locked by a running process / read-only fail here and are
        // counted as failures — a partial clear is safe.
        match std::fs::remove_file(p) {
            Ok(()) => {
                outcome.removed_files += 1;
                outcome.removed_bytes += size;
            }
            Err(_) => outcome.failed_files += 1,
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
    outcome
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

        let outcome = delete_stale_in(&dir, 30);
        assert_eq!(outcome.removed_files, 1, "only the stale file is removed");
        assert_eq!(outcome.removed_bytes, 4096);
        assert_eq!(outcome.failed_files, 0);
        assert!(!old.exists(), "stale file must be gone");
        assert!(fresh.exists(), "fresh file must be kept");
        assert!(dir.exists(), "root must never be pruned");
        assert!(!sub.exists(), "emptied sub-directory must be pruned");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_stale_counts_failures_without_inflating_removed() {
        let dir = std::env::temp_dir().join("devspace_cleanup_readonly_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let blocked = dir.join("blocked.bin");
        std::fs::write(&blocked, vec![b'a'; 4096]).unwrap();

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // An exclusive handle makes remove_file fail with a sharing
            // violation — a deterministic way to inject a deletion failure
            // (stable API; PermissionsExt went unstable on newer std).
            let guard = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&blocked)
                .unwrap();
            let outcome = delete_stale_in(&dir, 0);
            drop(guard);
            assert_eq!(outcome.failed_files, 1, "the undeletable file is counted");
            assert_eq!(outcome.removed_files, 0, "failures must not inflate removals");
            assert_eq!(outcome.removed_bytes, 0, "failed bytes must not be counted");
            assert!(blocked.exists(), "failed file must stay");
        }
        #[cfg(not(windows))]
        {
            // On unix a normal file in TEMP is deletable; the contract then
            // is plain success.
            let outcome = delete_stale_in(&dir, 0);
            assert_eq!(outcome.removed_files, 1);
            assert_eq!(outcome.failed_files, 0);
        }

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

        let outcome = clear_dir_contents(&dir);
        assert_eq!(outcome.removed_files, 2, "every file is removed");
        assert_eq!(outcome.removed_bytes, 300);
        assert_eq!(outcome.failed_files, 0);
        assert!(dir.exists(), "root must be kept");
        assert!(!dir.join("a.txt").exists());
        assert!(!sub.join("b.txt").exists());
        assert!(!sub.exists(), "emptied sub-dirs must be pruned");

        let _ = std::fs::remove_dir_all(&dir);
    }
}