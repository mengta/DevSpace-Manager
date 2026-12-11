use std::path::PathBuf;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// Platform app-data directory containing `devspace-manager`:
/// `%APPDATA%` on Windows, `~/.local/share` on Linux,
/// `~/Library/Application Support` on macOS.
pub fn app_data_dir() -> AppResult<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        std::env::var("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
            .map_err(|_| AppError::IoError("HOME env var not set".into()))?
    } else if cfg!(target_os = "linux") {
        std::env::var("XDG_DATA_HOME")
            .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.local/share")))
            .map(PathBuf::from)
            .map_err(|_| AppError::IoError("HOME env var not set".into()))?
    } else {
        std::env::var("APPDATA")
            .map(PathBuf::from)
            .map_err(|_| AppError::IoError("APPDATA env var not set".into()))?
    };
    let dir = base.join("devspace-manager");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// `%APPDATA%\devspace-manager\state.db`
pub fn db_path() -> AppResult<PathBuf> {
    Ok(app_data_dir()?.join("state.db"))
}

/// Open the SQLite database in WAL mode and ensure the schema is current.
pub fn open_db() -> AppResult<Connection> {
    let path = db_path()?;
    let conn = Connection::open(&path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    run_migrations(&conn)?;
    Ok(conn)
}

/// Current schema version.
const SCHEMA_VERSION: u32 = 1;

fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;
    let current: u32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if current < 1 {
        create_v1(conn)?;
        mark_version(conn, 1)?;
    }
    Ok(())
}

fn mark_version(conn: &Connection, v: u32) -> AppResult<()> {
    let now = chrono::Utc::now().timestamp();
    conn.execute(
        "INSERT OR REPLACE INTO schema_version (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![v as i64, now],
    )?;
    Ok(())
}

/// V1 schema: all tables required by the domain layer.
fn create_v1(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS migration_tasks (
            id TEXT PRIMARY KEY,
            source_path TEXT NOT NULL,
            target_path TEXT NOT NULL,
            target_drive TEXT NOT NULL,
            tool TEXT NOT NULL,
            method TEXT NOT NULL,
            verify_level TEXT NOT NULL,
            source_handling TEXT NOT NULL,
            status TEXT NOT NULL,
            state TEXT NOT NULL,
            total_bytes INTEGER NOT NULL DEFAULT 0,
            processed_bytes INTEGER NOT NULL DEFAULT 0,
            file_count INTEGER NOT NULL DEFAULT 0,
            processed_files INTEGER NOT NULL DEFAULT 0,
            speed_bps INTEGER NOT NULL DEFAULT 0,
            started_at INTEGER,
            finished_at INTEGER,
            snapshot_id TEXT,
            error_message TEXT,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_tasks_status_created
            ON migration_tasks (status, created_at);
        CREATE INDEX IF NOT EXISTS idx_tasks_tool_created
            ON migration_tasks (tool, created_at);

        CREATE TABLE IF NOT EXISTS rollback_snapshots (
            id TEXT PRIMARY KEY,
            task_id TEXT NOT NULL,
            tool TEXT NOT NULL,
            source_path TEXT NOT NULL,
            method TEXT NOT NULL,
            status TEXT NOT NULL,
            manifest_json TEXT NOT NULL,
            config_backup_json TEXT,
            created_at INTEGER NOT NULL,
            used_at INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_snapshots_task_created
            ON rollback_snapshots (task_id, created_at);

        CREATE TABLE IF NOT EXISTS automation_rules (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            rule_type TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            target_drive TEXT,
            method TEXT,
            verify_level TEXT NOT NULL,
            threshold_percent INTEGER,
            scan_scope TEXT,
            consecutive_failures INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_rules_enabled_type
            ON automation_rules (enabled, rule_type);

        CREATE TABLE IF NOT EXISTS managed_directories (
            id TEXT PRIMARY KEY,
            tool TEXT NOT NULL,
            dir_type TEXT NOT NULL,
            path TEXT NOT NULL,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            installed INTEGER NOT NULL DEFAULT 1,
            migratable INTEGER NOT NULL DEFAULT 1,
            not_migratable_reason TEXT,
            migrated_to TEXT,
            config_key TEXT,
            scanned_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS audit_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts INTEGER NOT NULL,
            level TEXT NOT NULL,
            operation TEXT NOT NULL,
            target TEXT NOT NULL,
            result TEXT NOT NULL,
            operator TEXT NOT NULL,
            task_id TEXT,
            details TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_audit_ts ON audit_logs (ts);
        CREATE INDEX IF NOT EXISTS idx_audit_task ON audit_logs (task_id);

        CREATE TABLE IF NOT EXISTS scan_cache (
            id INTEGER PRIMARY KEY,
            tool TEXT NOT NULL,
            dir_type TEXT NOT NULL,
            path TEXT NOT NULL,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            installed INTEGER NOT NULL DEFAULT 1,
            migratable INTEGER NOT NULL DEFAULT 1,
            not_migratable_reason TEXT,
            scanned_at INTEGER NOT NULL
        );
        ",
    )?;
    Ok(())
}

/// Run inside a transaction. Commits if `f` returns Ok, rolls back on Err.
pub fn transaction<F, T>(conn: &mut Connection, f: F) -> AppResult<T>
where
    F: FnOnce(&rusqlite::Transaction) -> AppResult<T>,
{
    let tx = conn.transaction()?;
    let result = f(&tx)?;
    tx.commit()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_db_creates_schema() {
        // Uses the real %APPDATA% path. The schema must exist and be
        // queryable; the tables may legitimately hold real records created by
        // the app itself, so only assert that counting succeeds.
        let conn = open_db().unwrap();
        for table in ["migration_tasks", "rollback_snapshots", "automation_rules"] {
            conn.query_row(
                &format!("SELECT COUNT(*) FROM {}", table),
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or_else(|e| panic!("table {} missing: {}", table, e));
        }
    }
}