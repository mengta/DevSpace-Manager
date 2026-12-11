#[cfg(windows)]
pub mod cargo;
pub mod docker;
pub mod gradle;
pub mod maven;
pub mod npm;
pub mod pip;
pub mod pnpm;
pub mod wsl;

use std::path::{Path, PathBuf};

use crate::domain::models::ToolType;
use crate::error::{AppError, AppResult};

/// Backup of an original config file before rewriting.
#[derive(Debug, Clone)]
pub struct ConfigFileBackup {
    pub path: PathBuf,
    pub original_content: Vec<u8>,
}

/// Cross-platform user home directory (USERPROFILE on Windows, HOME on
/// Unix). Falls back to the current directory when neither is set.
pub(crate) fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// Rewrite the tool's official config so it points at `target` instead of
/// `source`. Returns backups of every file touched (for snapshot/rollback).
pub fn rewrite_config(
    tool: ToolType,
    source: &Path,
    target: &Path,
) -> AppResult<Vec<ConfigFileBackup>> {
    match tool {
        ToolType::Docker => docker::rewrite(source, target),
        ToolType::Maven => maven::rewrite(source, target),
        ToolType::Gradle => gradle::rewrite(source, target),
        ToolType::Npm => npm::rewrite(source, target),
        ToolType::Pnpm => pnpm::rewrite(source, target),
        ToolType::Python => pip::rewrite(source, target),
        ToolType::Cargo => {
            // cargo.rs uses the Windows registry; cfg is not allowed on match
            // arms, so the platform split lives inside the block.
            #[cfg(windows)]
            {
                cargo::rewrite(source, target)
            }
            #[cfg(not(windows))]
            {
                Err(AppError::FsUnsupported(
                    "Cargo 环境改写仅支持 Windows（注册表 CARGO_HOME）".into(),
                ))
            }
        }
        ToolType::Wsl => wsl::rewrite(source, target),
        // Cleanup-only tools have no official config to rewrite.
        ToolType::HuggingFace
        | ToolType::Go
        | ToolType::Playwright
        | ToolType::Uv
        | ToolType::Yarn
        | ToolType::Temp => Ok(Vec::new()),
        ToolType::Node => Err(AppError::FsUnsupported(
            "Node.js 本身无可迁移缓存目录，请使用 npm/pnpm".into(),
        )),
    }
}

/// Read a config file for backup; returns None if the file does not exist.
pub(crate) fn backup(path: &Path) -> AppResult<Option<ConfigFileBackup>> {
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read(path)?;
    Ok(Some(ConfigFileBackup {
        path: path.to_path_buf(),
        original_content: content,
    }))
}

/// Restore a backed-up config file (overwriting the current one).
pub fn restore(backup: &ConfigFileBackup) -> AppResult<()> {
    if let Some(parent) = backup.path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&backup.path, &backup.original_content)?;
    Ok(())
}