use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use tokio::fs;


use crate::error::{AppError, AppResult};

/// Progress snapshot emitted during a copy operation.
#[derive(Debug, Clone)]
pub struct CopyProgress {
    pub processed_bytes: u64,
    pub total_bytes: u64,
    pub processed_files: u64,
    pub file_count: u64,
}

/// Recursively copy `src` into `dst` (dst is created if missing).
///
/// - `cancel`: when set to true the copy aborts with `AppError::MigrationFailed`.
/// - `progress`: invoked after each file with the latest `CopyProgress`.
/// - Resume: a target file that already exists with the same size is skipped
///   (cheap resume; full hash-based resume is the verifier's job).
pub async fn copy_dir(
    src: &Path,
    dst: &Path,
    cancel: Arc<AtomicBool>,
    progress: Arc<dyn Fn(CopyProgress) + Send + Sync>,
) -> AppResult<()> {
    if !src.exists() {
        return Err(AppError::MigrationFailed(format!(
            "source does not exist: {}",
            src.display()
        )));
    }
    let entries = crate::infra::fs::walk::walk(src, &[])?;
    copy_dir_with_entries(src, dst, entries, cancel, progress).await
}

/// Same as `copy_dir` but reuses a pre-computed directory listing — the Saga
/// walks the source tree exactly once and shares it with snapshot/copy.
pub async fn copy_dir_with_entries(
    src: &Path,
    dst: &Path,
    entries: Vec<crate::infra::fs::walk::FileEntry>,
    cancel: Arc<AtomicBool>,
    progress: Arc<dyn Fn(CopyProgress) + Send + Sync>,
) -> AppResult<()> {
    let (file_count, total_bytes) = entries
        .iter()
        .fold((0u64, 0u64), |(c, s), e| {
            if e.is_dir { (c, s) } else { (c + 1, s + e.size) }
        });
    let processed_bytes = Arc::new(AtomicU64::new(0));
    let processed_files = Arc::new(AtomicU64::new(0));

    copy_inner(
        src,
        dst,
        entries,
        cancel.clone(),
        progress.clone(),
        file_count,
        total_bytes,
        processed_bytes.clone(),
        processed_files.clone(),
    )
    .await?;

    emit(progress, file_count, total_bytes, &processed_bytes, &processed_files);
    Ok(())
}

async fn copy_inner(
    src: &Path,
    dst: &Path,
    entries: Vec<crate::infra::fs::walk::FileEntry>,
    cancel: Arc<AtomicBool>,
    progress: Arc<dyn Fn(CopyProgress) + Send + Sync>,
    file_count: u64,
    total_bytes: u64,
    processed_bytes: Arc<AtomicU64>,
    processed_files: Arc<AtomicU64>,
) -> AppResult<()> {
    // Throttle progress events: one IPC event per file floods the UI on
    // large trees and measurably slows the copy down.
    let last_emit = Arc::new(std::sync::Mutex::new(std::time::Instant::now()));
    let throttled: Arc<dyn Fn(CopyProgress) + Send + Sync> = {
        let raw = progress.clone();
        let last = last_emit.clone();
        Arc::new(move |p: CopyProgress| {
            let mut last = last.lock().unwrap();
            if last.elapsed() >= std::time::Duration::from_millis(150) {
                *last = std::time::Instant::now();
                drop(last);
                raw(p);
            }
        })
    };
    let progress = throttled;

    // First create directory skeleton (serial, cheap).
    for e in &entries {
        if e.is_dir {
            let rel = PathBuf::from(&e.relative_path);
            let target = dst.join(&rel);
            std::fs::create_dir_all(&target)?;
        }
    }
    // Then copy files with bounded concurrency (large dirs dominate wall time).
    const PARALLEL: usize = 16;
    let mut set: tokio::task::JoinSet<Result<(), AppError>> = tokio::task::JoinSet::new();
    let mut inflight = 0usize;
    let mut first_err: Option<AppError> = None;

    for e in &entries {
        if e.is_dir {
            continue;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::MigrationFailed("cancelled".into()));
        }
        // Bounded window: wait for a free worker slot.
        while inflight >= PARALLEL {
            if let Some(res) = set.join_next().await {
                inflight -= 1;
                match res {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => {
                        if first_err.is_none() {
                            first_err = Some(err);
                        }
                    }
                    Err(je) => {
                        if first_err.is_none() {
                            first_err = Some(AppError::IoError(je.to_string()));
                        }
                    }
                }
                emit(
                    progress.clone(),
                    file_count,
                    total_bytes,
                    &processed_bytes,
                    &processed_files,
                );
            }
        }
        let rel = PathBuf::from(&e.relative_path);
        let from = src.join(&rel);
        let to = dst.join(&rel);

        // Resume: skip if target exists with identical size.
        let mut skip = false;
        if let Ok(meta) = std::fs::metadata(&to) {
            if meta.len() == e.size {
                skip = true;
            }
        }
        if skip {
            processed_bytes.fetch_add(e.size, Ordering::Relaxed);
            processed_files.fetch_add(1, Ordering::Relaxed);
            emit(
                progress.clone(),
                file_count,
                total_bytes,
                &processed_bytes,
                &processed_files,
            );
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let cancel2 = cancel.clone();
        let pb = processed_bytes.clone();
        let pf = processed_files.clone();
        let from2 = from.clone();
        let to2 = to.clone();
        let e_size = e.size;
        set.spawn(async move {
            if cancel2.load(Ordering::Relaxed) {
                return Err(AppError::MigrationFailed("cancelled".into()));
            }
            let r = fs::copy(&from2, &to2).await;
            match r {
                Ok(_) => {
                    pb.fetch_add(e_size, Ordering::Relaxed);
                    pf.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                }
                Err(err) => Err(AppError::IoError(format!(
                    "copy {} -> {}: {}",
                    from2.display(),
                    to2.display(),
                    err
                ))),
            }
        });
        inflight += 1;
    }

    // Drain remaining tasks.
    while let Some(res) = set.join_next().await {
        match res {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
            Err(je) => {
                if first_err.is_none() {
                    first_err = Some(AppError::IoError(je.to_string()));
                }
            }
        }
        emit(
            progress.clone(),
            file_count,
            total_bytes,
            &processed_bytes,
            &processed_files,
        );
    }
    if let Some(err) = first_err {
        return Err(err);
    }
    Ok(())
}

fn emit(
    progress: Arc<dyn Fn(CopyProgress) + Send + Sync>,
    file_count: u64,
    total_bytes: u64,
    processed_bytes: &AtomicU64,
    processed_files: &AtomicU64,
) {
    progress(CopyProgress {
        processed_bytes: processed_bytes.load(Ordering::Relaxed),
        total_bytes,
        processed_files: processed_files.load(Ordering::Relaxed),
        file_count,
    });
}

/// Convenience: copy a single file synchronously (used by config backup).
pub fn copy_file_sync(from: &Path, to: &Path) -> AppResult<()> {
    std::fs::copy(from, to)?;
    Ok(())
}

/// Synchronous recursive directory copy. Used by rollback compensation where
/// no async runtime is available (spawn_blocking context).
pub fn copy_dir_sync(src: &Path, dst: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_sync(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn copy_empty_dir() {
        let src = std::env::temp_dir().join("devspace_copy_src");
        let dst = std::env::temp_dir().join("devspace_copy_dst");
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&src).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress: Arc<dyn Fn(CopyProgress) + Send + Sync> =
            Arc::new(|_| {});
        copy_dir(&src, &dst, cancel, progress).await.unwrap();
        assert!(dst.exists());
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// Exercises the 8-way concurrent path with a nested tree large enough to
    /// span multiple scheduling windows.
    #[tokio::test]
    async fn copy_nested_tree_concurrent() {
        let base = std::env::temp_dir().join("devspace_copy_concurrent");
        let src = base.join("src");
        let dst = base.join("dst");
        let _ = std::fs::remove_dir_all(&base);
        // 20 files across nested dirs; a few are MBs to occupy the window
        // alongside small ones.
        let mut expected_bytes = 0u64;
        let mut expected_files = 0u64;
        for i in 0..20 {
            let rel = if i % 3 == 0 {
                format!("sub{}\\deep\\f{}.bin", i, i)
            } else {
                format!("sub{}\\f{}.bin", i, i)
            };
            let p = src.join(&rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let size = if i % 5 == 0 { 2 * 1024 * 1024 } else { 1024 };
            std::fs::write(&p, vec![b'x'; size]).unwrap();
            expected_bytes += size as u64;
            expected_files += 1;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let last: Arc<std::sync::Mutex<Option<CopyProgress>>> =
            Arc::new(std::sync::Mutex::new(None));
        let last2 = last.clone();
        let progress: Arc<dyn Fn(CopyProgress) + Send + Sync> =
            Arc::new(move |p: CopyProgress| {
                *last2.lock().unwrap() = Some(p);
            });

        copy_dir(&src, &dst, cancel, progress).await.unwrap();

        // Every byte landed in the target tree.
        let entries = crate::infra::fs::walk::walk(&dst, &[]).unwrap();
        let copied: u64 = entries
            .iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.size)
            .sum();
        assert_eq!(copied, expected_bytes, "all bytes must land in target");

        // Final progress reflects full completion.
        let fin = last.lock().unwrap().clone().expect("progress must fire");
        assert_eq!(fin.processed_bytes, expected_bytes);
        assert_eq!(fin.processed_files, expected_files);
        assert_eq!(fin.file_count, expected_files);
        assert_eq!(fin.total_bytes, expected_bytes);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn copy_cancelled_aborts() {
        let src = std::env::temp_dir().join("devspace_copy_cancel_src");
        let dst = std::env::temp_dir().join("devspace_copy_cancel_dst");
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();

        let cancel = Arc::new(AtomicBool::new(true)); // pre-cancelled
        let progress: Arc<dyn Fn(CopyProgress) + Send + Sync> = Arc::new(|_| {});
        let err = copy_dir(&src, &dst, cancel, progress)
            .await
            .expect_err("pre-cancelled copy must fail");
        assert!(err.to_string().contains("cancelled"));

        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }
}