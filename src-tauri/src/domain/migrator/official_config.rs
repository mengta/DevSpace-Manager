use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::migrator::strategy::{MigrationContext, MigrationOutput, MigrationStrategy};
use crate::domain::models::MigrationMethod;
use crate::error::{AppError, AppResult};

/// Official config migration: delegate to the tool's ConfigRewriter to point
/// its config at the new path, then move the data.
pub struct OfficialConfigStrategy;

impl MigrationStrategy for OfficialConfigStrategy {
    fn method(&self) -> MigrationMethod {
        MigrationMethod::OfficialConfig
    }

    fn execute(&self, ctx: &MigrationContext) -> AppResult<MigrationOutput> {
        if ctx.is_cancelled() {
            return Err(AppError::MigrationFailed("cancelled".into()));
        }
        // 1. Move data to target (plain copy; source handling decided later).
        copy_to_target(ctx)?;

        // 2. Rewrite the tool's official config to point at the target.
        crate::domain::config_rewriter::rewrite_config(ctx.tool, &ctx.source, &ctx.target)?;

        Ok(MigrationOutput {
            target_path: ctx.target.clone(),
            redirected: true,
            summary: format!(
                "official config rewritten: {} -> {}",
                ctx.source.display(),
                ctx.target.display()
            ),
        })
    }
}

/// Shared copy step used by strategies that physically relocate data.
pub(crate) fn copy_to_target(ctx: &MigrationContext) -> AppResult<()> {
    if !ctx.source.exists() {
        return Err(AppError::MigrationFailed(format!(
            "source missing: {}",
            ctx.source.display()
        )));
    }
    // Ensure target parent exists.
    if let Some(parent) = ctx.target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let cancel = ctx.cancel.clone();
    let progress = ctx.progress.clone();
    let processed = ctx.processed_bytes.clone();
    let total = ctx.total_bytes.clone();
    let progress_adapter: Arc<dyn Fn(crate::infra::fs::copy::CopyProgress) + Send + Sync> =
        Arc::new(move |p| {
            processed.store(p.processed_bytes, std::sync::atomic::Ordering::Relaxed);
            total.store(p.total_bytes, std::sync::atomic::Ordering::Relaxed);
            (progress)(p.processed_bytes, p.total_bytes, p.processed_files, p.file_count);
        });
    // tokio::fs copy needs a runtime; block on a current-thread runtime.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::MigrationFailed(e.to_string()))?;
    rt.block_on(crate::infra::fs::copy::copy_dir_with_entries(
        &ctx.source,
        &ctx.target,
        ctx.entries.clone(),
        cancel,
        progress_adapter,
    ))?;
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn _unused(_p: PathBuf) {}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64};

    fn noop_progress() -> Arc<dyn Fn(u64, u64, u64, u64) + Send + Sync> {
        Arc::new(|_, _, _, _| {})
    }

    fn make_ctx(src: PathBuf, dst: PathBuf) -> MigrationContext {
        MigrationContext {
            source: src.clone(),
            target: dst,
            tool: crate::domain::models::ToolType::Maven,
            method: crate::domain::models::MigrationMethod::Junction,
            entries: crate::infra::fs::walk::walk(&src, &[]).unwrap_or_default(),
            cancel: Arc::new(AtomicBool::new(false)),
            progress: noop_progress(),
            processed_bytes: Arc::new(AtomicU64::new(0)),
            total_bytes: Arc::new(AtomicU64::new(0)),
        }
    }

    #[test]
    fn copy_to_target_copies_nested_tree() {
        let tmp = std::env::temp_dir().join("devspace_copy_to_target_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let src = tmp.join("src");
        let dst = tmp.join("dst");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        std::fs::write(src.join("sub").join("b.txt"), b"world").unwrap();

        let ctx = make_ctx(src.clone(), dst.clone());
        copy_to_target(&ctx).expect("copy_to_target failed");

        assert!(
            dst.join("a.txt").exists(),
            "target dir/file missing after copy_to_target"
        );
        assert!(dst.join("sub").join("b.txt").exists(), "nested file missing");
        assert_eq!(std::fs::read_to_string(dst.join("a.txt")).unwrap(), "hello");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // Junctions only exist on Windows/NTFS — skip the end-to-end test elsewhere.
    #[cfg(windows)]
    #[test]
    fn junction_strategy_end_to_end() {
        let tmp = std::env::temp_dir().join("devspace_junction_e2e_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let src = tmp.join("src");
        let dst = tmp.join("dst");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"data").unwrap();

        let ctx = make_ctx(src.clone(), dst.clone());
        let out = crate::domain::migrator::junction::JunctionStrategy.execute(&ctx);
        // Junction creation may fail on non-NTFS temp; only require data safety.
        match out {
            Ok(_) => {
                assert!(
                    dst.join("a.txt").exists(),
                    "data must land in target before redirect"
                );
            }
            Err(e) => {
                // On failure the source must still hold the data (compensation).
                assert!(
                    src.join("a.txt").exists(),
                    "source data lost after failed junction: {}",
                    e
                );
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}