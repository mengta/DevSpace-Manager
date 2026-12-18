use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::domain::models::DevEnvironment;
use crate::error::AppResult;

/// Run a default scan and cache the result in `scan_cache`.
pub async fn scan_default(conn: &Connection, size_timeout_secs: u64) -> AppResult<Vec<DevEnvironment>> {
    let envs = crate::domain::scanner::default_scan::scan_default(size_timeout_secs).await?;
    cache_scan(conn, &envs)?;
    Ok(envs)
}

/// Read-side drive-letter fallback (R1-09): resolve missing drive letters
/// from the path and write them back once. Rows that cannot be resolved stay
/// NULL and are warned — per-drive statistics exclude them (R1-10).
pub fn backfill_drive_letters(conn: &Connection) {
    let mut stmt = match conn.prepare("SELECT path FROM scan_cache WHERE drive_letter IS NULL") {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("scan_cache drive-letter fallback query failed: {e}");
            return;
        }
    };
    let paths: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map(|rows| rows.filter_map(|e| e.ok()).collect())
        .unwrap_or_default();
    drop(stmt);
    for path in paths {
        match crate::domain::models::drive_letter_of(&path) {
            Some(d) => {
                if let Err(e) = conn.execute(
                    "UPDATE scan_cache SET drive_letter = ?1 WHERE path = ?2 AND drive_letter IS NULL",
                    rusqlite::params![d, path],
                ) {
                    tracing::warn!("scan_cache drive_letter backfill failed: {e}");
                }
            }
            None => {
                tracing::warn!(
                    "scan_cache row has no resolvable drive letter, excluded from per-drive stats: {}",
                    path
                );
            }
        }
    }
}

/// Return the most recent cached scan result, or `None`.
pub fn get_cached(conn: &Connection) -> AppResult<Option<Vec<DevEnvironment>>> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM scan_cache", [], |r| r.get(0))?;
    if count == 0 {
        return Ok(None);
    }
    // Legacy rows without a drive letter get one from their path (R1-09).
    backfill_drive_letters(conn);
    // Reconstruct a minimal view: the cache stores per-directory rows; we group
    // by tool into DevEnvironment stubs. Full reconstruction is best-effort.
    let mut stmt = conn.prepare(
        "SELECT tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason,
                drive_letter, scan_status, resolve_source, migrated_to
         FROM scan_cache ORDER BY tool",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, String>(8)?,
            r.get::<_, String>(9)?,
            r.get::<_, Option<String>>(10)?,
        ))
    })?;
    let mut envs: std::collections::HashMap<String, DevEnvironment> = std::collections::HashMap::new();
    for row in rows {
        let (tool, dir_type, path, size, installed, migratable, reason, drive, status, source, migrated_to) =
            row?;
        // Rows the fallback could not resolve stay None (R1-10: excluded
        // from per-drive statistics downstream).
        let drive_letter = drive;
        let env = envs.entry(tool.clone()).or_insert_with(|| DevEnvironment {
            tool: parse_tool(&tool),
            display_name: tool.clone(),
            installed: true,
            version: None,
            executable_path: None,
            directories: vec![],
            health: crate::domain::models::HealthState::Unknown,
            supports_official_config: false,
        });
        env.directories.push(crate::domain::models::ManagedDirectory {
            id: format!("cache-{}-{}", tool, path),
            tool: env.tool,
            dir_type: parse_dir_type(&dir_type),
            path,
            size_bytes: size as u64,
            installed: installed != 0,
            migratable: migratable != 0,
            not_migratable_reason: reason,
            // The migrated state survives a reload — losing it here made the
            // UI show the migrate button for already-migrated directories.
            migrated_to,
            config_key: None,
            drive_letter,
            scan_status: parse_scan_status(&status),
            resolve_source: parse_resolve_source(&source),
        });
    }
    Ok(Some(envs.into_values().collect()))
}

/// Force a fresh scan (clears cache first).
pub async fn scan_refresh(conn: &Connection, size_timeout_secs: u64) -> AppResult<Vec<DevEnvironment>> {
    conn.execute("DELETE FROM scan_cache", [])?;
    scan_default(conn, size_timeout_secs).await
}

/// Existing migrated_to mapping (path → target). Rebuilding the cache must
/// carry these over — dropping them resurrected the migrate button for
/// already-migrated directories (root cause of the state-sync bug).
fn existing_migrations(conn: &Connection, tool: Option<&str>) -> Vec<(String, String)> {
    let sql = match tool {
        Some(_) => "SELECT path, migrated_to FROM scan_cache WHERE migrated_to IS NOT NULL AND tool = ?1",
        None => "SELECT path, migrated_to FROM scan_cache WHERE migrated_to IS NOT NULL",
    };
    let mut stmt = match conn.prepare(sql) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("scan_cache migrated_to lookup failed: {e}");
            return Vec::new();
        }
    };
    stmt.query_map(rusqlite::params_from_iter(tool), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })
    .map(|rows| rows.filter_map(|e| e.ok()).collect())
    .unwrap_or_default()
}

/// Insert one cache row; `migrated_to` is written through so rebuilds keep
/// the migrated state.
fn insert_dir_row(
    conn: &Connection,
    dir: &crate::domain::models::ManagedDirectory,
    migrated_to: Option<&str>,
    now: i64,
) -> AppResult<()> {
    // The scanned entity's own migrated state wins; the previous row's value
    // is the fallback for rebuilds (rescans never re-detect the migration).
    let mt = dir.migrated_to.as_deref().or(migrated_to);
    conn.execute(
        "INSERT INTO scan_cache (tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason, scanned_at,
                                 drive_letter, scan_status, resolve_source, migrated_to)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        rusqlite::params![
            format!("{:?}", dir.tool),
            format!("{:?}", dir.dir_type),
            dir.path,
            dir.size_bytes as i64,
            dir.installed as i64,
            dir.migratable as i64,
            dir.not_migratable_reason,
            now,
            dir.drive_letter,
            format!("{:?}", dir.scan_status),
            format!("{:?}", dir.resolve_source),
            mt,
        ],
    )?;
    Ok(())
}

pub fn cache_scan(conn: &Connection, envs: &[DevEnvironment]) -> AppResult<()> {
    let migrations: std::collections::HashMap<String, String> =
        existing_migrations(conn, None).into_iter().collect();
    conn.execute("DELETE FROM scan_cache", [])?;
    let now = chrono::Utc::now().timestamp();
    for env in envs {
        for dir in &env.directories {
            let mt = migrations.get(&dir.path).map(|s| s.as_str());
            insert_dir_row(conn, dir, mt, now)?;
        }
    }
    Ok(())
}

/// Replace ONE tool's cache rows with a freshly scanned environment.
/// migrated_to values of surviving paths are preserved; rows whose path no
/// longer resolves simply disappear (they will be re-created on the next
/// full scan).
pub fn update_tool_cache(conn: &Connection, env: &DevEnvironment) -> AppResult<()> {
    let tool_str = format!("{:?}", env.tool);
    let migrations: std::collections::HashMap<String, String> =
        existing_migrations(conn, Some(&tool_str)).into_iter().collect();
    conn.execute("DELETE FROM scan_cache WHERE tool = ?1", [&tool_str])?;
    let now = chrono::Utc::now().timestamp();
    for dir in &env.directories {
        let mt = migrations.get(&dir.path).map(|s| s.as_str());
        insert_dir_row(conn, dir, mt, now)?;
    }
    Ok(())
}

fn parse_tool(s: &str) -> crate::domain::models::ToolType {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or(crate::domain::models::ToolType::Docker)
}
fn parse_dir_type(s: &str) -> crate::domain::models::DirType {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or(crate::domain::models::DirType::Cache)
}
fn parse_scan_status(s: &str) -> crate::domain::models::ScanStatus {
    match s {
        "Partial" => crate::domain::models::ScanStatus::Partial,
        "Timeout" => crate::domain::models::ScanStatus::Timeout,
        _ => crate::domain::models::ScanStatus::Completed,
    }
}
fn parse_resolve_source(s: &str) -> crate::domain::models::ResolveSource {
    match s {
        "Env" => crate::domain::models::ResolveSource::Env,
        "Probed" => crate::domain::models::ResolveSource::Probed,
        _ => crate::domain::models::ResolveSource::Inferred,
    }
}

#[allow(dead_code)]
fn _unused_mutex() -> Arc<Mutex<()>> {
    Arc::new(Mutex::new(()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{DevEnvironment, DirType, ManagedDirectory, ResolveSource, ScanStatus, ToolType};

    fn mem_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::infra::store::sqlite::run_migrations(&conn).unwrap();
        conn
    }

    fn dir(tool: ToolType, path: &str, size: u64) -> ManagedDirectory {
        ManagedDirectory {
            id: format!("t-{}", path),
            tool,
            dir_type: DirType::Cache,
            path: path.into(),
            size_bytes: size,
            installed: true,
            migratable: true,
            not_migratable_reason: None,
            migrated_to: None,
            config_key: None,
            drive_letter: None,
            scan_status: ScanStatus::Completed,
            resolve_source: ResolveSource::Inferred,
        }
    }

    fn env(tool: ToolType, dirs: Vec<ManagedDirectory>) -> DevEnvironment {
        DevEnvironment {
            tool,
            display_name: format!("{:?}", tool),
            installed: true,
            version: None,
            executable_path: None,
            directories: dirs,
            health: crate::domain::models::HealthState::Unknown,
            supports_official_config: false,
        }
    }

    // ── migrated_to preservation (root cause of the resurrected button) ────

    #[test]
    fn cache_scan_preserves_migrated_to_across_rebuilds() {
        let conn = mem_conn();
        let mut d = dir(ToolType::Cargo, "C:\\t\\registry", 1000);
        d.migrated_to = Some("D:\\moved\\registry".into());
        cache_scan(&conn, &[env(ToolType::Cargo, vec![d])]).unwrap();

        // A later full rescan finds a smaller size (post-cleanup) — the
        // migrated state must survive the DELETE+INSERT rebuild.
        let rescanned = dir(ToolType::Cargo, "C:\\t\\registry", 40);
        cache_scan(&conn, &[env(ToolType::Cargo, vec![rescanned])]).unwrap();

        let cached = get_cached(&conn).unwrap().unwrap();
        let cargo = cached.iter().find(|e| matches!(e.tool, ToolType::Cargo)).unwrap();
        let row = cargo.directories.iter().find(|d| d.path == "C:\\t\\registry").unwrap();
        assert_eq!(row.size_bytes, 40);
        assert_eq!(row.migrated_to.as_deref(), Some("D:\\moved\\registry"),
            "a rescan must NOT resurrect the migrate button for migrated dirs");
    }

    #[test]
    fn get_cached_returns_migrated_to() {
        let conn = mem_conn();
        let mut d = dir(ToolType::Maven, "C:\\t\\m2", 500);
        d.migrated_to = Some("E:\\m2-target".into());
        cache_scan(&conn, &[env(ToolType::Maven, vec![d])]).unwrap();
        let cached = get_cached(&conn).unwrap().unwrap();
        let maven = cached.iter().find(|e| matches!(e.tool, ToolType::Maven)).unwrap();
        assert_eq!(maven.directories[0].migrated_to.as_deref(), Some("E:\\m2-target"));
    }

    #[test]
    fn update_tool_cache_replaces_rows_and_keeps_migrated_to() {
        let conn = mem_conn();
        let mut d = dir(ToolType::Cargo, "C:\\t\\registry", 1000);
        d.migrated_to = Some("D:\\moved".into());
        cache_scan(&conn, &[env(ToolType::Cargo, vec![d.clone()])]).unwrap();

        // Post-delete rescan: same path, real remaining size 0.
        let fresh = dir(ToolType::Cargo, "C:\\t\\registry", 0);
        update_tool_cache(&conn, &env(ToolType::Cargo, vec![fresh])).unwrap();

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM scan_cache WHERE tool = 'Cargo'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "old rows are replaced, not duplicated");
        let size: i64 = conn
            .query_row("SELECT size_bytes FROM scan_cache WHERE path = 'C:\\t\\registry'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(size, 0);
        let mt: Option<String> = conn
            .query_row("SELECT migrated_to FROM scan_cache WHERE path = 'C:\\t\\registry'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mt.as_deref(), Some("D:\\moved"), "per-tool rescan keeps migrated_to");
    }
}