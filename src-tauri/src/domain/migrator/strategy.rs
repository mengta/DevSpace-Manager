use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::domain::models::{MigrationMethod, ToolType};
use crate::error::AppResult;

/// Inputs handed to every migration strategy.
pub struct MigrationContext {
    pub source: PathBuf,
    pub target: PathBuf,
    pub tool: ToolType,
    pub method: MigrationMethod,
    /// Cancel token; strategies must poll `is_cancelled()`.
    pub cancel: Arc<AtomicBool>,
    /// Progress callback: (processed_bytes, total_bytes, processed_files, file_count).
    pub progress: Arc<dyn Fn(u64, u64, u64, u64) + Send + Sync>,
    /// Pre-computed directory listing shared across snapshot/copy/progress
    /// (single-walk optimization for large trees).
    pub entries: Vec<crate::infra::fs::walk::FileEntry>,
    /// Running counter of processed bytes (shared across phases).
    pub processed_bytes: Arc<AtomicU64>,
    pub total_bytes: Arc<AtomicU64>,
}

impl MigrationContext {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn emit_progress(&self, processed_files: u64, file_count: u64) {
        (self.progress)(
            self.processed_bytes.load(Ordering::Relaxed),
            self.total_bytes.load(Ordering::Relaxed),
            processed_files,
            file_count,
        );
    }
}

/// What a strategy leaves behind after a successful run.
#[derive(Debug, Clone)]
pub struct MigrationOutput {
    /// The effective target path where data now lives.
    pub target_path: PathBuf,
    /// Whether a redirect (junction/symlink/config) was created at the source.
    pub redirected: bool,
    /// Human-readable summary of what the strategy did.
    pub summary: String,
}

/// The extension point for migration methods. Implementations:
/// `official_config`, `junction`, `symlink`, `file_copy`.
pub trait MigrationStrategy: Send + Sync {
    fn method(&self) -> MigrationMethod;

    /// Execute the migration. Must be idempotent w.r.t. resume: a re-run after
    /// interruption should skip already-copied files.
    fn execute(&self, ctx: &MigrationContext) -> AppResult<MigrationOutput>;
}

/// Pick the strategy implementation for a `MigrationMethod`.
pub fn select(method: MigrationMethod) -> Box<dyn MigrationStrategy> {
    match method {
        MigrationMethod::OfficialConfig => Box::new(super::official_config::OfficialConfigStrategy),
        MigrationMethod::Junction => {
            #[cfg(windows)]
            {
                Box::new(super::junction::JunctionStrategy)
            }
            #[cfg(not(windows))]
            {
                Box::new(super::unsupported::UnsupportedStrategy)
            }
        }
        MigrationMethod::Symlink => Box::new(super::symlink::SymlinkStrategy),
        MigrationMethod::FileCopy => Box::new(super::file_copy::FileCopyStrategy),
    }
}