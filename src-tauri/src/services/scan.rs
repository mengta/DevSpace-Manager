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

/// Return the most recent cached scan result, or `None`.
pub fn get_cached(conn: &Connection) -> AppResult<Option<Vec<DevEnvironment>>> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM scan_cache", [], |r| r.get(0))?;
    if count == 0 {
        return Ok(None);
    }
    // Reconstruct a minimal view: the cache stores per-directory rows; we group
    // by tool into DevEnvironment stubs. Full reconstruction is best-effort.
    let mut stmt = conn.prepare(
        "SELECT tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason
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
        ))
    })?;
    let mut envs: std::collections::HashMap<String, DevEnvironment> = std::collections::HashMap::new();
    for row in rows {
        let (tool, dir_type, path, size, installed, migratable, reason) = row?;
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
            migrated_to: None,
            config_key: None,
        });
    }
    Ok(Some(envs.into_values().collect()))
}

/// Force a fresh scan (clears cache first).
pub async fn scan_refresh(conn: &Connection, size_timeout_secs: u64) -> AppResult<Vec<DevEnvironment>> {
    conn.execute("DELETE FROM scan_cache", [])?;
    scan_default(conn, size_timeout_secs).await
}

pub fn cache_scan(conn: &Connection, envs: &[DevEnvironment]) -> AppResult<()> {
    conn.execute("DELETE FROM scan_cache", [])?;
    let now = chrono::Utc::now().timestamp();
    for env in envs {
        for dir in &env.directories {
            conn.execute(
                "INSERT INTO scan_cache (tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason, scanned_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    format!("{:?}", dir.tool),
                    format!("{:?}", dir.dir_type),
                    dir.path,
                    dir.size_bytes as i64,
                    dir.installed as i64,
                    dir.migratable as i64,
                    dir.not_migratable_reason,
                    now,
                ],
            )?;
        }
    }
    Ok(())
}

fn parse_tool(s: &str) -> crate::domain::models::ToolType {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or(crate::domain::models::ToolType::Docker)
}
fn parse_dir_type(s: &str) -> crate::domain::models::DirType {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or(crate::domain::models::DirType::Cache)
}

#[allow(dead_code)]
fn _unused_mutex() -> Arc<Mutex<()>> {
    Arc::new(Mutex::new(()))
}