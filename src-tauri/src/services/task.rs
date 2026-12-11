use std::collections::HashSet;
use std::sync::Mutex;

use once_cell::sync::Lazy;
use rusqlite::Connection;

use crate::domain::models::{MigrationTask, TaskStatus, ToolType};
use crate::error::{AppError, AppResult};

/// Per-source-directory mutex set so two migrations on the same source cannot
/// run concurrently. Different sources may run in parallel.
static ACTIVE_SOURCES: Lazy<Mutex<HashSet<String>>> = Lazy::new(|| Mutex::new(HashSet::new()));

/// Acquire the source lock. Returns `Err(Conflict)` if already active.
pub fn acquire(source: &str) -> AppResult<SourceGuard> {
    let mut set = ACTIVE_SOURCES.lock().unwrap();
    if set.contains(source) {
        return Err(AppError::Conflict(format!(
            "源目录已有迁移在进行中: {}",
            source
        )));
    }
    set.insert(source.to_string());
    Ok(SourceGuard {
        source: source.to_string(),
    })
}

/// RAII guard that releases the source lock on drop.
pub struct SourceGuard {
    source: String,
}

impl Drop for SourceGuard {
    fn drop(&mut self) {
        let mut set = ACTIVE_SOURCES.lock().unwrap();
        set.remove(&self.source);
    }
}

/// Validate a state transition. Returns `Err` for illegal jumps.
pub fn validate_transition(from: TaskStatus, to: TaskStatus) -> AppResult<()> {
    use TaskStatus::*;
    let allowed = match (from, to) {
        (Pending, Running) => true,
        (Running, Completed) => true,
        (Running, Failed) => true,
        (Running, Cancelled) => true,
        (Running, Interrupted) => true,
        (Failed, RolledBack) => true,
        (Cancelled, RolledBack) => true,
        (Interrupted, Running) => true, // resume
        (Interrupted, RolledBack) => true,
        (Failed, Pending) => true, // retry
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(AppError::Conflict(format!(
            "非法状态跳转: {:?} -> {:?}",
            from, to
        )))
    }
}

/// List tasks with optional filters.
pub fn list(
    conn: &Connection,
    status: Option<TaskStatus>,
    tool: Option<ToolType>,
    limit: u32,
) -> AppResult<Vec<MigrationTask>> {
    let mut sql = String::from(
        "SELECT id, source_path, target_path, target_drive, tool, method, verify_level,
                source_handling, status, state, total_bytes, processed_bytes, file_count,
                processed_files, speed_bps, started_at, finished_at, snapshot_id, error_message
         FROM migration_tasks WHERE 1=1",
    );
    let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(s) = status {
        sql.push_str(" AND status = ?");
        params.push(Box::new(format!("{:?}", s)));
    }
    if let Some(t) = tool {
        sql.push_str(" AND tool = ?");
        params.push(Box::new(format!("{:?}", t)));
    }
    sql.push_str(" ORDER BY started_at DESC LIMIT ?");
    params.push(Box::new(limit));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        params.iter().map(|b| b.as_ref()).collect::<Vec<_>>().as_slice(),
        |r| {
            Ok(MigrationTask {
                id: r.get(0)?,
                source_path: r.get(1)?,
                target_path: r.get(2)?,
                target_drive: r.get(3)?,
                tool: parse(r.get::<_, String>(4)?),
                method: parse(r.get::<_, String>(5)?),
                verify_level: parse(r.get::<_, String>(6)?),
                source_handling: parse(r.get::<_, String>(7)?),
                status: parse(r.get::<_, String>(8)?),
                state: parse(r.get::<_, String>(9)?),
                total_bytes: r.get::<_, i64>(10)? as u64,
                processed_bytes: r.get::<_, i64>(11)? as u64,
                file_count: r.get::<_, i64>(12)? as u64,
                processed_files: r.get::<_, i64>(13)? as u64,
                speed_bps: r.get::<_, i64>(14)? as u64,
                started_at: r.get(15)?,
                finished_at: r.get(16)?,
                snapshot_id: r.get(17)?,
                error_message: r.get(18)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Return one task by id.
pub fn detail(conn: &Connection, task_id: &str) -> AppResult<MigrationTask> {
    list(conn, None, None, u32::MAX)?
        .into_iter()
        .find(|t| t.id == task_id)
        .ok_or_else(|| AppError::CheckFailed(format!("任务不存在: {}", task_id)))
}

/// Return phase-structured log entries for a task.
pub fn log(conn: &Connection, task_id: &str) -> AppResult<Vec<TaskLogEntry>> {
    let records = crate::domain::audit::logger::query(conn, Some(task_id), None, None, 1000)?;
    Ok(records
        .into_iter()
        .map(|r| TaskLogEntry {
            ts: r.ts,
            phase: r.operation,
            level: format!("{:?}", r.level),
            message: format!("{} -> {}", r.target, r.result),
        })
        .collect())
}

/// Export a task's log to a file; returns the written path.
pub fn export_log(conn: &Connection, task_id: &str, dest: &str) -> AppResult<String> {
    let entries = log(conn, task_id)?;
    let mut text = String::new();
    for e in &entries {
        text.push_str(&format!("[{}] {} {}: {}\n", e.ts, e.level, e.phase, e.message));
    }
    std::fs::write(dest, text)?;
    Ok(dest.to_string())
}

/// On startup, mark any `Running` tasks as `Interrupted` (they did not finish).
pub fn mark_interrupted_on_startup(conn: &Connection) -> AppResult<()> {
    conn.execute(
        "UPDATE migration_tasks SET status = 'Interrupted' WHERE status = 'Running'",
        [],
    )?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TaskLogEntry {
    pub ts: i64,
    pub phase: String,
    pub level: String,
    pub message: String,
}

fn parse<T: serde::de::DeserializeOwned>(s: String) -> T {
    serde_json::from_str(&format!("\"{}\"", s))
        .unwrap_or_else(|_| serde_json::from_str(&s).unwrap_or_else(|_| panic!("parse {}", s)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use TaskStatus::*;

    #[test]
    fn legal_transitions_pass() {
        validate_transition(Pending, Running).unwrap();
        validate_transition(Running, Completed).unwrap();
        validate_transition(Running, Failed).unwrap();
        validate_transition(Failed, RolledBack).unwrap();
        validate_transition(Interrupted, Running).unwrap();
    }

    #[test]
    fn illegal_transitions_rejected() {
        assert!(validate_transition(Completed, Running).is_err());
        assert!(validate_transition(Pending, Completed).is_err());
        assert!(validate_transition(RolledBack, Running).is_err());
    }

    #[test]
    fn source_lock_is_exclusive() {
        let _g = acquire("C:\\test\\lock").unwrap();
        let second = acquire("C:\\test\\lock");
        assert!(second.is_err());
    }
}