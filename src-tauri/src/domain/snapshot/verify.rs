use std::path::Path;

use crate::domain::models::{RollbackSnapshot, SnapshotStatus};
use crate::error::AppResult;

/// Verify a snapshot's on-disk artifacts are intact. Returns the (possibly
/// updated) status. A snapshot whose manifest or config backups are missing is
/// marked `Corrupted` and must not be used for rollback.
pub fn verify(snapshot: &RollbackSnapshot) -> AppResult<SnapshotStatus> {
    let dir = crate::infra::store::sqlite::app_data_dir()?
        .join("snapshots")
        .join(&snapshot.id);
    if !dir.exists() {
        return Ok(SnapshotStatus::Corrupted);
    }
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.exists() {
        return Ok(SnapshotStatus::Corrupted);
    }
    // Validate manifest JSON parses.
    let text = std::fs::read_to_string(&manifest_path)?;
    if serde_json::from_str::<crate::domain::models::FileManifest>(&text).is_err() {
        return Ok(SnapshotStatus::Corrupted);
    }
    // Validate every config backup file exists.
    if let Some(cb) = &snapshot.config_backup {
        for f in &cb.files {
            if !Path::new(&f.original_content).exists() {
                return Ok(SnapshotStatus::Corrupted);
            }
        }
    }
    Ok(snapshot.status)
}

/// Retention cleanup: keep the `retain` most recent snapshots, drop the rest.
/// Returns the IDs that were removed.
pub fn cleanup(snapshots: &mut Vec<RollbackSnapshot>, retain: usize) -> AppResult<Vec<String>> {
    if snapshots.len() <= retain {
        return Ok(Vec::new());
    }
    // Sort by created_at ascending so the oldest are at the front.
    snapshots.sort_by_key(|s| s.created_at);
    let drop_count = snapshots.len() - retain;
    let mut removed = Vec::with_capacity(drop_count);
    for s in snapshots.drain(..drop_count) {
        let dir = crate::infra::store::sqlite::app_data_dir()?
            .join("snapshots")
            .join(&s.id);
        let _ = std::fs::remove_dir_all(&dir);
        removed.push(s.id);
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_drops_oldest() {
        let mut snaps = vec![
            RollbackSnapshot {
                id: "old".into(),
                created_at: 1,
                ..make_stub()
            },
            RollbackSnapshot {
                id: "new".into(),
                created_at: 2,
                ..make_stub()
            },
        ];
        let removed = cleanup(&mut snaps, 1).unwrap();
        assert_eq!(removed, vec!["old".to_string()]);
        assert_eq!(snaps.len(), 1);
    }

    fn make_stub() -> RollbackSnapshot {
        RollbackSnapshot {
            id: String::new(),
            task_id: String::new(),
            tool: crate::domain::models::ToolType::Maven,
            source_path: String::new(),
            method: crate::domain::models::MigrationMethod::FileCopy,
            status: SnapshotStatus::Active,
            manifest: crate::domain::models::FileManifest {
                root: String::new(),
                entries: vec![],
                total_bytes: 0,
                file_count: 0,
            },
            config_backup: None,
            created_at: 0,
            used_at: None,
        }
    }
}