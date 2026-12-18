use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::time::timeout;

use crate::domain::models::ScanStatus;
use crate::error::AppResult;

/// Check the stop deadline every N entries so a hit deadline always leaves
/// at least this many entries counted (Timeout keeps a real partial value).
const CHECK_EVERY: usize = 64;

/// True when `path` itself is a symlink or NTFS junction (reparse point).
///
/// Walkers always follow the ROOT entry even with `follow_links(false)`, so
/// every size/deletion entry point must check this first — otherwise a
/// DeleteAndLink migration leaves a junction whose real target gets measured
/// (double counting) or wiped (data loss).
pub fn is_symlink_root(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

/// One first-level subdirectory aggregate (direct child of the scanned root).
#[derive(Debug, Clone, Default)]
pub struct SubDirStat {
    /// Absolute path of the subdirectory.
    pub path: String,
    /// Total bytes of every file under this subdirectory tree.
    pub size_bytes: u64,
    /// Total number of files under this subdirectory tree.
    pub file_count: u64,
}

/// Rich size statistics for one directory tree (R1-11, design 2.1.2).
/// A `Timeout`/`Partial` status always carries the bytes actually collected
/// so far — never a fabricated 0.
#[derive(Debug, Clone, Default)]
pub struct SizeOutcome {
    pub size_bytes: u64,
    pub file_count: u64,
    pub status: ScanStatus,
    /// Newest file mtime across the tree, unix seconds; `None` when unknown.
    pub max_mtime: Option<i64>,
    /// Aggregates for the root's direct subdirectories (one walk, decision 10).
    pub subdirs: Vec<SubDirStat>,
}

/// Shared counters so an externally-timed-out walk still yields its partial
/// totals (the blocking task keeps running after the tokio timeout fires).
#[derive(Debug, Default)]
struct SharedStats {
    size: AtomicU64,
    files: AtomicU64,
    errors: AtomicU64,
    max_mtime: AtomicI64,
    /// Set by the worker when its deadline check fired.
    timed_out: AtomicU64,
    /// Set when the optional cancel flag was observed (R3-05).
    cancelled: AtomicU64,
    subdirs: Mutex<HashMap<String, (u64, u64)>>,
}

impl SharedStats {
    fn snapshot(&self, timed_out: bool) -> SizeOutcome {
        SizeOutcome {
            size_bytes: self.size.load(Ordering::Relaxed),
            file_count: self.files.load(Ordering::Relaxed),
            status: status_from(self.errors.load(Ordering::Relaxed), timed_out),
            max_mtime: mtime_from(self.max_mtime.load(Ordering::Relaxed)),
            subdirs: subdirs_from(&self.subdirs.lock().unwrap().clone()),
        }
    }
}

/// Status decision extracted as a pure function for exhaustive testing.
fn status_from(errors: u64, timed_out: bool) -> ScanStatus {
    if timed_out {
        ScanStatus::Timeout
    } else if errors > 0 {
        ScanStatus::Partial
    } else {
        ScanStatus::Completed
    }
}

fn mtime_from(secs: i64) -> Option<i64> {
    if secs > 0 { Some(secs) } else { None }
}

fn subdirs_from(map: &HashMap<String, (u64, u64)>) -> Vec<SubDirStat> {
    let mut out: Vec<SubDirStat> = map
        .iter()
        .map(|(path, (size, files))| SubDirStat {
            path: path.clone(),
            size_bytes: *size,
            file_count: *files,
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn unix_secs(t: std::io::Result<SystemTime>) -> i64 {
    t.ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Asynchronously compute rich statistics for a directory tree.
///
/// The walk checks its deadline every `CHECK_EVERY` entries; on a deadline hit
/// it stops early and reports `Timeout` with the partial totals. An extra
/// outer tokio timeout (`timeout_secs * 2 + 5`) guards against a wedged walk:
/// when it fires, the shared counters still provide the partial totals.
pub async fn dir_size_detail(path: &Path, timeout_secs: u64) -> AppResult<SizeOutcome> {
    if !path.exists() || is_symlink_root(path) {
        // Missing paths and link roots both report zero: a junction's
        // contents belong to its target, never to the link itself.
        return Ok(SizeOutcome::default());
    }
    let shared = Arc::new(SharedStats::default());
    let root = path.to_path_buf();
    let deadline = Duration::from_secs(timeout_secs);
    let worker_shared = Arc::clone(&shared);
    let handle = tokio::task::spawn_blocking(move || {
        walk_stats(&root, deadline, &worker_shared, None);
    });
    // The inner deadline is the primary stop; the outer guard only covers a
    // walk wedged on a single stuck syscall (well past any deadline check).
    let outer = deadline.saturating_mul(2) + Duration::from_secs(5);
    match timeout(outer, handle).await {
        // Walk finished (possibly early-exit on deadline): the worker already
        // wrote the authoritative status into `timed_out`; recompute here.
        Ok(Ok(())) => {
            let errors = shared.errors.load(Ordering::Relaxed);
            let timed_out = shared.timed_out.load(Ordering::Relaxed) != 0;
            let status = status_from(errors, timed_out);
            Ok(SizeOutcome {
                size_bytes: shared.size.load(Ordering::Relaxed),
                file_count: shared.files.load(Ordering::Relaxed),
                status,
                max_mtime: mtime_from(shared.max_mtime.load(Ordering::Relaxed)),
                subdirs: subdirs_from(&shared.subdirs.lock().unwrap().clone()),
            })
        }
        // Worker panicked: keep whatever was collected.
        Ok(Err(_)) => Ok(shared.snapshot(false)),
        // Outer guard fired: partial totals from shared counters.
        Err(_) => Ok(shared.snapshot(true)),
    }
}

/// Asynchronously compute the total byte size of a directory tree.
///
/// Returns `Ok(0)` for missing paths. On timeout the partial total collected
/// so far is returned (graceful degradation), never a fabricated 0.
pub async fn dir_size(path: &Path, timeout_secs: u64) -> AppResult<u64> {
    let outcome = dir_size_detail(path, timeout_secs).await?;
    Ok(outcome.size_bytes)
}

/// Synchronous size used by quick paths (already on a blocking context).
/// Unaffected by the async rework: migration-side `count_and_size` keeps its
/// exact-count semantics (NFR-05).
pub fn dir_size_sync(path: &Path) -> u64 {
    if !path.exists() || is_symlink_root(path) {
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

/// Synchronous detailed statistics for contexts without a tokio runtime
/// (cleanup preview, measurement helpers).
pub(crate) fn dir_stats_sync(path: &Path, timeout_secs: u64) -> SizeOutcome {
    if !path.exists() || is_symlink_root(path) {
        return SizeOutcome::default();
    }
    let shared = SharedStats::default();
    walk_stats(path, Duration::from_secs(timeout_secs), &shared, None);
    let errors = shared.errors.load(Ordering::Relaxed);
    let timed_out = shared.timed_out.load(Ordering::Relaxed) != 0;
    shared.snapshot(timed_out)
}

/// Cancellable variant of `dir_size_detail` for the discovery engine
/// (R3-05): the walk checks `cancel` every `CHECK_EVERY` entries and stops
/// early with status=Partial (never pretending completeness).
pub async fn dir_size_detail_cancellable(
    path: &Path,
    timeout_secs: u64,
    cancel: Arc<std::sync::atomic::AtomicBool>,
) -> SizeOutcome {
    if !path.exists() || is_symlink_root(path) {
        return SizeOutcome::default();
    }
    let shared = Arc::new(SharedStats::default());
    let root = path.to_path_buf();
    let deadline = Duration::from_secs(timeout_secs);
    let worker_shared = Arc::clone(&shared);
    let handle = tokio::task::spawn_blocking(move || {
        walk_stats(&root, deadline, &worker_shared, Some(&cancel));
    });
    let outer = deadline.saturating_mul(2) + Duration::from_secs(5);
    match timeout(outer, handle).await {
        Ok(Ok(())) => {
            let errors = shared.errors.load(Ordering::Relaxed);
            let timed_out = shared.timed_out.load(Ordering::Relaxed) != 0;
            let cancelled = shared.cancelled.load(Ordering::Relaxed) != 0;
            // Cancelled scans report Partial: the totals are real but not
            // the whole tree.
            let status = if cancelled {
                ScanStatus::Partial
            } else {
                status_from(errors, timed_out)
            };
            SizeOutcome {
                size_bytes: shared.size.load(Ordering::Relaxed),
                file_count: shared.files.load(Ordering::Relaxed),
                status,
                max_mtime: mtime_from(shared.max_mtime.load(Ordering::Relaxed)),
                subdirs: subdirs_from(&shared.subdirs.lock().unwrap().clone()),
            }
        }
        Ok(Err(_)) => shared.snapshot(false),
        Err(_) => shared.snapshot(true),
    }
}

/// Walk `root`, accumulating stats into `shared`. Stops early once the
/// deadline passes (checked every `CHECK_EVERY` entries) or the optional
/// cancel flag is set (discovery scan cancellation, R3-05).
fn walk_stats(
    root: &Path,
    deadline: Duration,
    shared: &SharedStats,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) {

    let start = Instant::now();
    let mut seen = 0usize;
    for entry in walkdir::WalkDir::new(root).follow_links(false) {
        seen += 1;
        if seen % CHECK_EVERY == 0 {
            if start.elapsed() >= deadline {
                shared.timed_out.store(1, Ordering::Relaxed);
                return;
            }
            if let Some(flag) = cancel {
                if flag.load(Ordering::Relaxed) {
                    // Cancelled: mark partial so callers never mistake the
                    // partial totals for a complete scan (R3-05).
                    shared.cancelled.store(1, Ordering::Relaxed);
                    return;
                }
            }
        }
        let Ok(entry) = entry else {
            shared.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            shared.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        let len = meta.len();
        shared.size.fetch_add(len, Ordering::Relaxed);
        shared.files.fetch_add(1, Ordering::Relaxed);
        shared.max_mtime.fetch_max(unix_secs(meta.modified()), Ordering::Relaxed);
        if let Ok(rel) = entry.path().strip_prefix(root) {
            if let Some(top) = rel.components().next() {
                // Only aggregate into a subdirectory bucket when the file is
                // NOT directly under the root itself.
                if rel.components().count() > 1 || top.as_os_str() != rel.as_os_str() {
                    let key = root.join(top).to_string_lossy().to_string();
                    let mut map = shared.subdirs.lock().unwrap();
                    let agg = map.entry(key).or_insert((0, 0));
                    agg.0 += len;
                    agg.1 += 1;
                }
            }
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn mtime_of(p: &Path) -> i64 {
        unix_secs(std::fs::metadata(p).unwrap().modified())
    }

    #[tokio::test]
    async fn dir_size_missing_is_zero() {
        let p = std::path::PathBuf::from("Z:\\no\\such\\path\\devspace");
        assert_eq!(dir_size(&p, 5).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn detail_completed_counts_sizes_files_and_subdirs() {
        let dir = std::env::temp_dir().join("devspace_size_completed_test");
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("child");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("root.bin"), vec![b'a'; 100]).unwrap();
        std::fs::write(sub.join("a.bin"), vec![b'b'; 200]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![b'c'; 300]).unwrap();

        let out = dir_size_detail(&dir, 30).await.unwrap();
        assert_eq!(out.status, ScanStatus::Completed);
        assert_eq!(out.size_bytes, 600);
        assert_eq!(out.file_count, 3);
        assert_eq!(out.max_mtime, Some(mtime_of(&sub.join("b.bin"))));
        assert_eq!(out.subdirs.len(), 1, "only `child` aggregates, root file excluded");
        assert_eq!(out.subdirs[0].size_bytes, 500);
        assert_eq!(out.subdirs[0].file_count, 2);

        // dir_size stays a thin wrapper with the same totals.
        assert_eq!(dir_size(&dir, 30).await.unwrap(), 600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn detail_timeout_keeps_partial_size_not_zero() {
        // 300 files: the first deadline check happens after CHECK_EVERY(64)
        // entries, so a 0-second deadline must stop the walk with real data.
        let dir = std::env::temp_dir().join("devspace_size_timeout_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..300 {
            std::fs::write(dir.join(format!("f{}.bin", i)), vec![b'x'; 10]).unwrap();
        }

        let out = dir_size_detail(&dir, 0).await.unwrap();
        assert_eq!(out.status, ScanStatus::Timeout);
        assert!(out.size_bytes > 0, "timeout must keep the partial total, got {}", out.size_bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_from_covers_all_branches() {
        assert_eq!(status_from(0, false), ScanStatus::Completed);
        assert_eq!(status_from(3, false), ScanStatus::Partial);
        assert_eq!(status_from(0, true), ScanStatus::Timeout);
        assert_eq!(status_from(3, true), ScanStatus::Timeout, "timeout wins over partial");
    }

    // ── link-root protection (AC9: junction targets must never be counted) ──

    #[test]
    fn symlink_root_size_is_zero_not_target_size() {
        // Platform-appropriate link: junction on Windows, symlink elsewhere.
        let real = std::env::temp_dir().join("devspace_size_link_real");
        let link = std::env::temp_dir().join("devspace_size_link");
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_dir_all(&link);
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("data.bin"), vec![b'x'; 1000]).unwrap();

        let made = if cfg!(windows) {
            std::fs::create_dir_all(&link).unwrap();
            crate::infra::winapi::junction::create_junction(&link, &real).is_ok()
        } else {
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&real, &link).is_ok()
            }
            #[cfg(not(unix))]
            {
                false
            }
        };
        if !made {
            // Environment cannot create links (no privilege on Windows) —
            // the invariant still holds for a missing path.
            assert_eq!(dir_size_sync(&link), 0);
        } else {
            assert!(is_symlink_root(&link), "the created root must be detected as a link");
            assert_eq!(dir_size_sync(&link), 0, "link root must not report target size");
            let sync = dir_stats_sync(&link, 5);
            assert_eq!(sync.size_bytes, 0);
            assert_eq!(sync.file_count, 0);
        }
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_dir_all(&link);
    }
}