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
const SCHEMA_VERSION: u32 = 3;

/// Apply the migration ladder to an already-open connection (exposed for
/// tests that build in-memory databases).
pub(crate) fn run_migrations(conn: &Connection) -> AppResult<()> {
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
    if current < 2 {
        migrate_v2(conn)?;
        mark_version(conn, 2)?;
    }
    if current < 3 {
        migrate_v3(conn)?;
        mark_version(conn, 3)?;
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
pub(crate) fn create_v1(conn: &Connection) -> AppResult<()> {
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

/// V2 migration (T1-06): scan_cache gains drive attribution + scan status
/// columns, backfills drive letters, and pre-creates the discovery tables
/// (batch 3 reuses them without a schema bump). Whole migration wrapped in a
/// transaction: any failure rolls back to the v1 schema intact (5.1).
pub(crate) fn migrate_v2(conn: &Connection) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "
        ALTER TABLE scan_cache ADD COLUMN drive_letter TEXT;
        ALTER TABLE scan_cache ADD COLUMN scan_status TEXT NOT NULL DEFAULT 'Completed';
        ALTER TABLE scan_cache ADD COLUMN resolve_source TEXT NOT NULL DEFAULT 'Inferred';
        UPDATE scan_cache SET drive_letter = upper(substr(path, 1, 1))
            WHERE drive_letter IS NULL AND substr(path, 2, 1) == ':';

        CREATE TABLE IF NOT EXISTS discovery_sessions (
            id TEXT PRIMARY KEY,
            started_at INTEGER NOT NULL,
            finished_at INTEGER,
            status TEXT NOT NULL,
            roots_total INTEGER NOT NULL DEFAULT 0,
            roots_done INTEGER NOT NULL DEFAULT 0,
            incomplete_paths TEXT
        );
        CREATE TABLE IF NOT EXISTS discovery_results (
            session_id TEXT NOT NULL,
            path TEXT NOT NULL,
            category TEXT NOT NULL,
            tool TEXT,
            dir_type TEXT,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            file_count INTEGER NOT NULL DEFAULT 0,
            max_mtime INTEGER,
            subdirs_json TEXT,
            scan_status TEXT NOT NULL DEFAULT 'Completed',
            PRIMARY KEY (session_id, path)
        );
        CREATE INDEX IF NOT EXISTS idx_discovery_results_session
            ON discovery_results (session_id);
        ",
    )?;
    tx.commit()?;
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

/// V3 migration (state-sync fix): scan_cache gains `migrated_to` so the
/// migrated state survives rescan rebuilds and reloads. Before this column
/// existed, the migrate flow's `UPDATE scan_cache SET migrated_to = ?` was a
/// silent no-op (`let _ =`), which resurrected the migrate button for
/// already-migrated directories on every reload.
pub(crate) fn migrate_v3(conn: &Connection) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "
        ALTER TABLE scan_cache ADD COLUMN migrated_to TEXT;
        ",
    )?;
    tx.commit()?;
    Ok(())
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

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn).unwrap();
        conn
    }

    #[test]
    fn v2_adds_scan_cache_columns_and_discovery_tables() {
        let conn = mem();
        let mut cols: Vec<String> = Vec::new();
        let mut stmt = conn.prepare("PRAGMA table_info(scan_cache)").unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            cols.push(r.get::<_, String>(1).unwrap());
        }
        for col in ["drive_letter", "scan_status", "resolve_source"] {
            assert!(cols.iter().any(|c| c == col), "scan_cache must have column {}", col);
        }
        for table in ["discovery_sessions", "discovery_results"] {
            conn.query_row(&format!("SELECT COUNT(*) FROM {}", table), [], |r| r.get::<_, i64>(0))
                .unwrap_or_else(|e| panic!("table {} missing: {}", table, e));
        }
    }

    #[test]
    fn migrations_are_idempotent() {
        let conn = mem();
        // Running the ladder again must not error (double ALTER guard).
        run_migrations(&conn).unwrap();
        run_migrations(&conn).unwrap();
        let v: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 3);
    }

    #[test]
    fn v2_backfills_drive_letters_from_v1_rows() {
        // Start from a bare v1 database with legacy rows (no new columns).
        let conn = Connection::open_in_memory().unwrap();
        create_v1(&conn).unwrap();
        conn.execute(
            "INSERT INTO scan_cache (tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason, scanned_at)
             VALUES ('Maven', 'Dependency', 'D:\\m2\\repository', 100, 1, 1, NULL, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO scan_cache (tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason, scanned_at)
             VALUES ('Temp', 'Cache', 'weird-no-drive', 0, 1, 1, NULL, 1)",
            [],
        )
        .unwrap();

        run_migrations(&conn).unwrap();

        let d: Option<String> = conn
            .query_row(
                "SELECT drive_letter FROM scan_cache WHERE path = 'D:\\m2\\repository'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(d.as_deref(), Some("D"), "drive letter must be backfilled uppercased");
        // A row without a drive-shaped path stays NULL (read-side fallback).
        let d: Option<String> = conn
            .query_row(
                "SELECT drive_letter FROM scan_cache WHERE path = 'weird-no-drive'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(d.is_none());
        // Defaults are conservative: Completed / Inferred.
        let (s, src): (String, String) = conn
            .query_row(
                "SELECT scan_status, resolve_source FROM scan_cache WHERE path = 'weird-no-drive'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((s.as_str(), src.as_str()), ("Completed", "Inferred"));
    }
}