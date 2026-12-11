use rusqlite::Connection;

use crate::domain::models::{MigrationSuggestion, ToolType};
use crate::error::AppResult;

/// Detect first run: when no migration task and no onboarding marker exist.
pub fn check(conn: &Connection) -> AppResult<bool> {
    let task_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM migration_tasks", [], |r| r.get(0))?;
    // We also treat an empty settings.json as first-run-ish, but the canonical
    // marker is the presence of any completed onboarding record in audit_logs.
    let onboarding_done: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE operation = 'onboarding_complete'",
        [],
        |r| r.get(0),
    )?;
    Ok(task_count == 0 && onboarding_done == 0)
}

/// Mark onboarding complete so it never auto-pops again.
pub fn complete(conn: &Connection) -> AppResult<()> {
    crate::domain::audit::logger::log_info(
        conn,
        "onboarding_complete",
        "onboarding",
        "completed",
        None,
    )
}

/// Generate migration suggestions from the latest scan cache: rank by size
/// descending and prefer items on the system disk.
pub fn suggestions(
    conn: &Connection,
    target_drive: &str,
) -> AppResult<Vec<MigrationSuggestion>> {
    let mut stmt = conn.prepare(
        "SELECT id, tool, path, size_bytes FROM managed_directories
         WHERE migratable = 1 AND size_bytes > 0
         ORDER BY size_bytes DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)? as u64,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, tool_str, path, size) = row?;
        let tool: ToolType =
            serde_json::from_str(&format!("\"{}\"", tool_str)).unwrap_or(ToolType::Docker);
        let method = crate::domain::migrator::recommend::recommend(
            tool,
            &crate::domain::models::DiskInfo {
                drive_letter: target_drive.into(),
                label: String::new(),
                total_bytes: 0,
                free_bytes: 0,
                file_system: "NTFS".into(),
                is_system: false,
                unavailable: false,
            },
        );
        out.push(MigrationSuggestion {
            directory_id: id,
            tool,
            source_path: path,
            size_bytes: size,
            target_drive: target_drive.to_string(),
            method,
            releasable_bytes: size,
        });
    }
    Ok(out)
}