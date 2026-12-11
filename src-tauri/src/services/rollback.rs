use rusqlite::Connection;

use crate::domain::models::{RollbackSnapshot, SnapshotStatus};
use crate::error::{AppError, AppResult};

/// List all snapshots (most recent first).
pub fn list_snapshots(conn: &Connection) -> AppResult<Vec<RollbackSnapshot>> {
    let mut stmt = conn.prepare(
        "SELECT id, task_id, tool, source_path, method, status, manifest_json, config_backup_json, created_at, used_at
         FROM rollback_snapshots ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, i64>(8)?,
            r.get::<_, Option<i64>>(9)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, task_id, tool, source_path, method, status, manifest_json, _cb, created_at, used_at) = row?;
        let manifest: crate::domain::models::FileManifest =
            serde_json::from_str(&manifest_json).unwrap_or_else(|_| crate::domain::models::FileManifest {
                root: String::new(),
                entries: vec![],
                total_bytes: 0,
                file_count: 0,
            });
        out.push(RollbackSnapshot {
            id,
            task_id,
            tool: parse(&tool),
            source_path,
            method: parse(&method),
            status: parse(&status),
            manifest,
            config_backup: None,
            created_at,
            used_at,
        });
    }
    Ok(out)
}

/// Verify a snapshot's integrity. Returns the (possibly corrected) status.
pub fn verify_snapshot(conn: &Connection, snapshot_id: &str) -> AppResult<SnapshotStatus> {
    let snap = list_snapshots(conn)?
        .into_iter()
        .find(|s| s.id == snapshot_id)
        .ok_or_else(|| AppError::SnapshotCorrupted(format!("快照不存在: {}", snapshot_id)))?;
    let status = crate::domain::snapshot::verify::verify(&snap)?;
    if status == SnapshotStatus::Corrupted {
        conn.execute(
            "UPDATE rollback_snapshots SET status = 'Corrupted' WHERE id = ?1",
            rusqlite::params![snapshot_id],
        )?;
    }
    Ok(status)
}

/// Execute a rollback: verify → restore → mark used → audit.
pub fn execute(conn: &Connection, snapshot_id: &str) -> AppResult<()> {
    let status = verify_snapshot(conn, snapshot_id)?;
    if status == SnapshotStatus::Corrupted {
        return Err(AppError::SnapshotCorrupted(format!(
            "快照已损坏，无法回滚: {}",
            snapshot_id
        )));
    }
    let mut snap = list_snapshots(conn)?
        .into_iter()
        .find(|s| s.id == snapshot_id)
        .ok_or_else(|| AppError::SnapshotCorrupted(snapshot_id.to_string()))?;

    // Check the original location is not held by a process.
    let source = std::path::Path::new(&snap.source_path);
    if source.exists() {
        let holders = crate::domain::process::detector::list_holders(source)?;
        if !holders.is_empty() {
            return Err(AppError::Conflict(format!(
                "原位置被 {} 个进程占用，请先终止后再回滚",
                holders.len()
            )));
        }
    }

    crate::domain::snapshot::manager::restore(&snap)?;
    crate::domain::snapshot::manager::mark_used(&mut snap);
    conn.execute(
        "UPDATE rollback_snapshots SET status = 'Used', used_at = ?1 WHERE id = ?2",
        rusqlite::params![snap.used_at, snapshot_id],
    )?;
    // Clear the migrated flag in the scan cache so the Scan page reflects the
    // restored (original) location.
    let _ = conn.execute(
        "UPDATE scan_cache SET migrated_to = NULL WHERE path = ?1",
        rusqlite::params![snap.source_path],
    );
    crate::domain::audit::logger::log_info(
        conn,
        "rollback",
        &snap.source_path,
        "completed",
        Some(&snap.task_id),
    )?;
    Ok(())
}

/// Retention cleanup: keep the `retain` most recent, drop the rest.
pub fn cleanup(conn: &Connection, retain: usize) -> AppResult<Vec<String>> {
    let mut snaps = list_snapshots(conn)?;
    let removed = crate::domain::snapshot::verify::cleanup(&mut snaps, retain)?;
    for id in &removed {
        conn.execute(
            "DELETE FROM rollback_snapshots WHERE id = ?1",
            rusqlite::params![id],
        )?;
    }
    Ok(removed)
}

fn parse<T: serde::de::DeserializeOwned>(s: &str) -> T {
    serde_json::from_str(&format!("\"{}\"", s))
        .unwrap_or_else(|_| serde_json::from_str(s).unwrap_or_else(|_| panic!("parse {}", s)))
}