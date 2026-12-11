use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::ConfigFileBackup;
use crate::domain::models::{
    ConfigBackup, ConfigFileBackup as ModelConfigFileBackup, FileManifest, ManifestEntry,
    MigrationMethod, RollbackSnapshot, SnapshotStatus, ToolType,
};
use crate::error::{AppError, AppResult};

/// `%APPDATA%\devspace-manager\snapshots\<id>\`
fn snapshot_dir(id: &str) -> AppResult<PathBuf> {
    let dir = crate::infra::store::sqlite::app_data_dir()?
        .join("snapshots")
        .join(id);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Capture a pre-migration snapshot: enumerate the source tree into a manifest
/// and persist config backups under `snapshots/<id>/`.
pub fn generate(
    id: &str,
    task_id: &str,
    tool: ToolType,
    source: &Path,
    method: MigrationMethod,
    entries: Vec<crate::infra::fs::walk::FileEntry>,
    config_backups: &[ConfigFileBackup],
) -> AppResult<RollbackSnapshot> {
    let dir = snapshot_dir(id)?;
    let mut manifest_entries = Vec::with_capacity(entries.len());
    let mut total_bytes = 0u64;
    let mut file_count = 0u64;
    for e in &entries {
        if e.is_dir {
            continue;
        }
        file_count += 1;
        total_bytes += e.size;
        manifest_entries.push(ManifestEntry {
            relative_path: e.relative_path.clone(),
            size: e.size,
            sha256: None,
            is_dir: false,
        });
    }
    let manifest = FileManifest {
        root: source.to_string_lossy().to_string(),
        entries: manifest_entries,
        total_bytes,
        file_count,
    };

    // Persist config backups.
    let config_backup = if config_backups.is_empty() {
        None
    } else {
        let mut files = Vec::new();
        for (i, b) in config_backups.iter().enumerate() {
            let backup_path = dir.join(format!("config-{}.bak", i));
            std::fs::write(&backup_path, &b.original_content)?;
            files.push(ModelConfigFileBackup {
                path: b.path.to_string_lossy().to_string(),
                original_content: backup_path.to_string_lossy().to_string(),
                rewritten: true,
            });
        }
        Some(ConfigBackup { tool, files })
    };

    // Persist manifest JSON.
    let manifest_path = dir.join("manifest.json");
    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    std::fs::write(&manifest_path, manifest_json)?;

    let now = chrono::Utc::now().timestamp();
    Ok(RollbackSnapshot {
        id: id.to_string(),
        task_id: task_id.to_string(),
        tool,
        source_path: source.to_string_lossy().to_string(),
        method,
        status: SnapshotStatus::Active,
        manifest,
        config_backup,
        created_at: now,
        used_at: None,
    })
}

/// Restore a snapshot: reverse the migration in compensation order.
///
/// 1. Remove any redirect (junction/symlink) at the source.
/// 2. Restore backed-up config files.
/// 3. Recreate the source tree from the manifest (data copy-back is the
///    service layer's job; here we only restore configs & remove links).
pub fn restore(snapshot: &RollbackSnapshot) -> AppResult<()> {
    let source = Path::new(&snapshot.source_path);

    // 1. Remove redirect at source if present.
    if source.exists() {
        let meta = std::fs::symlink_metadata(source)?;
        if meta.file_type().is_symlink() {
            std::fs::remove_file(source)?;
        } else if is_reparse_point(source) {
            std::fs::remove_dir(source)?;
        }
    }

    // 2. Restore config backups.
    if let Some(cb) = &snapshot.config_backup {
        for f in &cb.files {
            let backup_file = Path::new(&f.original_content);
            if backup_file.exists() {
                let original = Path::new(&f.path);
                if let Some(parent) = original.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(backup_file, original)?;
            }
        }
    }

    Ok(())
}

/// Mark a snapshot as used (after a successful rollback).
pub fn mark_used(snapshot: &mut RollbackSnapshot) {
    snapshot.status = SnapshotStatus::Used;
    snapshot.used_at = Some(chrono::Utc::now().timestamp());
}

fn is_reparse_point(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x00000400;
        std::fs::symlink_metadata(path)
            .map(|m| (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        // On Unix, symlinks are detected via the file type directly.
        std::fs::symlink_metadata(path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_and_restore_config_backup() {
        let tmp = std::env::temp_dir().join("devspace_snapshot_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let src = tmp.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"hi").unwrap();

        let cfg = tmp.join("fake-config.txt");
        std::fs::write(&cfg, b"original").unwrap();
        let backup = ConfigFileBackup {
            path: cfg.clone(),
            original_content: b"original".to_vec(),
        };

        let entries = crate::infra::fs::walk::walk(&src, &[]).unwrap();
        let snap = generate(
            "test-snap-1",
            "test-task",
            ToolType::Maven,
            &src,
            MigrationMethod::Junction,
            entries,
            &[backup],
        )
        .unwrap();
        assert_eq!(snap.manifest.file_count, 1);

        // Simulate config corruption then restore.
        std::fs::write(&cfg, b"corrupted").unwrap();
        restore(&snap).unwrap();
        let after = std::fs::read_to_string(&cfg).unwrap();
        assert_eq!(after, "original");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}