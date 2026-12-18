use rusqlite::Connection;

use crate::domain::models::{
    DashboardOverview, DiskInfo, EnvUsage, MigrationTask, ToolType,
};
use crate::error::AppResult;

/// Aggregate dashboard data. Disk portion returns quickly; usage stats are
/// best-effort with the given timeout.
pub fn overview(
    conn: &Connection,
    disks: &[DiskInfo],
    threshold_percent: u8,
    size_timeout_secs: u64,
) -> AppResult<DashboardOverview> {
    // Usage per tool from scan_cache.
    let mut stmt = conn.prepare(
        "SELECT tool, COALESCE(SUM(size_bytes), 0) FROM scan_cache GROUP BY tool",
    )?;
    let rows = stmt.query_map([], |r| {
        let tool_str: String = r.get(0)?;
        let size: i64 = r.get(1)?;
        Ok((tool_str, size as u64))
    })?;
    let mut env_usage = Vec::new();
    for row in rows {
        let (tool_str, size) = row?;
        let tool: ToolType =
            serde_json::from_str(&format!("\"{}\"", tool_str)).unwrap_or(ToolType::Docker);
        env_usage.push(EnvUsage { tool, size_bytes: size });
    }
    env_usage.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    // Releasable estimate: ONLY directories actually on the system drive
    // (R1-10 — the old "attribute everything to C:" approximation is gone).
    let system_disk = disks.iter().find(|d| d.is_system);
    let releasable_bytes: u64 = if let Some(sys) = system_disk {
        // Legacy rows without a drive letter get one from their path first;
        // unresolvable rows stay NULL and are excluded (R1-09/10).
        crate::services::scan::backfill_drive_letters(conn);
        let mut stmt = conn.prepare(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM scan_cache WHERE drive_letter = ?1",
        )?;
        stmt.query_row(rusqlite::params![sys.drive_letter.to_uppercase()], |r| r.get(0))?
    } else {
        0
    };

    // Recent 5 tasks.
    let recent_tasks = recent_tasks(conn, 5)?;

    // Alerts: disks below threshold.
    let mut alerts = Vec::new();
    for d in disks {
        if d.unavailable || d.total_bytes == 0 {
            continue;
        }
        let free_percent = (d.free_bytes * 100) / d.total_bytes;
        if free_percent < threshold_percent as u64 {
            alerts.push(format!(
                "磁盘 {} 可用空间仅 {}%，低于阈值 {}%",
                d.drive_letter, free_percent, threshold_percent
            ));
        }
    }

    let _ = size_timeout_secs; // usage already from cache; timeout honoured by scanner
    let freed_bytes_total: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(total_bytes), 0) FROM migration_tasks WHERE status = 'Completed'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    Ok(DashboardOverview {
        disks: disks.to_vec(),
        env_usage,
        releasable_bytes,
        freed_bytes_total: freed_bytes_total as u64,
        recent_tasks,
        alerts,
    })
}

fn recent_tasks(conn: &Connection, limit: u32) -> AppResult<Vec<MigrationTask>> {
    let mut stmt = conn.prepare(
        "SELECT id, source_path, target_path, target_drive, tool, method, verify_level,
                source_handling, status, state, total_bytes, processed_bytes, file_count,
                processed_files, speed_bps, started_at, finished_at, snapshot_id, error_message
         FROM migration_tasks ORDER BY created_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(rusqlite::params![limit], |r| {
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
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn parse<T: serde::de::DeserializeOwned>(s: String) -> T {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or_else(|_| {
        // Fallback for enums that don't deserialize from the string form.
        serde_json::from_str(&s).unwrap_or_else(|_| panic!("cannot parse {}", s))
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn disk(letter: &str, is_system: bool) -> DiskInfo {
        DiskInfo {
            drive_letter: letter.into(),
            label: String::new(),
            total_bytes: 1_000_000,
            free_bytes: 500_000,
            file_system: "NTFS".into(),
            is_system,
            unavailable: false,
        }
    }

    fn seeded_mem_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::infra::store::sqlite::run_migrations(&conn).unwrap();
        let rows = [
            // (tool, dir_type, path, size, drive_letter)
            ("Maven", "Dependency", "C:\\Users\\X\\.m2\\repository", 10, Some("C")),
            ("Gradle", "Cache", "C:\\Users\\X\\.gradle", 20, Some("C")),
            ("Docker", "Data", "E:\\DockerData", 30, Some("E")),
            ("Cargo", "Cache", "C:\\Users\\X\\.cargo\\registry", 5, None), // legacy: resolvable
            ("Temp", "Cache", "weird-no-drive", 40, None),                 // unresolvable
        ];
        for (tool, dir_type, path, size, drive) in rows {
            conn.execute(
                "INSERT INTO scan_cache (tool, dir_type, path, size_bytes, installed, migratable, not_migratable_reason, scanned_at, drive_letter)
                 VALUES (?1, ?2, ?3, ?4, 1, 1, NULL, 1, ?5)",
                rusqlite::params![tool, dir_type, path, size, drive],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn releasable_counts_only_system_drive_directories() {
        let conn = seeded_mem_db();
        let disks = vec![disk("C", true), disk("D", false)];
        let overview = overview(&conn, &disks, 15, 60).unwrap();
        // Only the C: rows (10 + 20 + the resolvable legacy 5) count;
        // E: data and the unresolvable row are excluded (R1-10).
        assert_eq!(overview.releasable_bytes, 35);
    }

    #[test]
    fn releasable_is_zero_without_a_system_disk() {
        let conn = seeded_mem_db();
        let disks = vec![disk("D", false)];
        let overview = overview(&conn, &disks, 15, 60).unwrap();
        assert_eq!(overview.releasable_bytes, 0);
    }

    #[test]
    fn legacy_rows_get_backfilled_during_overview() {
        let conn = seeded_mem_db();
        let disks = vec![disk("C", true)];
        let _ = overview(&conn, &disks, 15, 60).unwrap();
        let d: Option<String> = conn
            .query_row(
                "SELECT drive_letter FROM scan_cache WHERE path = 'C:\\Users\\X\\.cargo\\registry'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(d.as_deref(), Some("C"), "legacy row must be backfilled (R1-09)");
        let d: Option<String> = conn
            .query_row(
                "SELECT drive_letter FROM scan_cache WHERE path = 'weird-no-drive'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(d.is_none(), "unresolvable row stays NULL and is excluded");
    }
}