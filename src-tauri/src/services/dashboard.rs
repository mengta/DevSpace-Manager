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

    // Releasable estimate: sum of usage on the system disk that could move.
    let system_disk = disks.iter().find(|d| d.is_system);
    let releasable_bytes: u64 = if let Some(sys) = system_disk {
        env_usage
            .iter()
            .filter(|u| {
                // Approximation: usage attributed to the system drive.
                sys.total_bytes > 0 && u.size_bytes > 0
            })
            .map(|u| u.size_bytes)
            .sum()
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