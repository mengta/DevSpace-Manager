use rusqlite::{params, Connection};

use crate::domain::models::LogLevel;
use crate::error::AppResult;

/// One audit record.
#[derive(Debug, Clone)]
pub struct AuditRecord {
    pub ts: i64,
    pub level: LogLevel,
    pub operation: String,
    pub target: String,
    pub result: String,
    pub operator: String,
    pub task_id: Option<String>,
    pub details: Option<String>,
}

/// Write a single audit record to the `audit_logs` table.
pub fn log(conn: &Connection, record: &AuditRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO audit_logs (ts, level, operation, target, result, operator, task_id, details)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            record.ts,
            format!("{:?}", record.level),
            record.operation,
            record.target,
            record.result,
            record.operator,
            record.task_id,
            record.details,
        ],
    )?;
    Ok(())
}

/// Convenience: log an info-level operation.
pub fn log_info(
    conn: &Connection,
    operation: &str,
    target: &str,
    result: &str,
    task_id: Option<&str>,
) -> AppResult<()> {
    log(
        conn,
        &AuditRecord {
            ts: chrono::Utc::now().timestamp(),
            level: LogLevel::Info,
            operation: operation.to_string(),
            target: target.to_string(),
            result: result.to_string(),
            operator: whoami(),
            task_id: task_id.map(|s| s.to_string()),
            details: None,
        },
    )
}

/// Convenience: log an error-level operation.
pub fn log_error(
    conn: &Connection,
    operation: &str,
    target: &str,
    result: &str,
    task_id: Option<&str>,
) -> AppResult<()> {
    log(
        conn,
        &AuditRecord {
            ts: chrono::Utc::now().timestamp(),
            level: LogLevel::Error,
            operation: operation.to_string(),
            target: target.to_string(),
            result: result.to_string(),
            operator: whoami(),
            task_id: task_id.map(|s| s.to_string()),
            details: None,
        },
    )
}

/// Convenience: log an info-level operation with structured JSON details
/// (R1-07: cleanup audit carries tool/dir_type/confirm/counts).
pub fn log_info_details(
    conn: &Connection,
    operation: &str,
    target: &str,
    result: &str,
    details: &serde_json::Value,
) -> AppResult<()> {
    log(
        conn,
        &AuditRecord {
            ts: chrono::Utc::now().timestamp(),
            level: LogLevel::Info,
            operation: operation.to_string(),
            target: target.to_string(),
            result: result.to_string(),
            operator: whoami(),
            task_id: None,
            details: Some(details.to_string()),
        },
    )
}

/// Query audit logs by task id and/or time range.
pub fn query(
    conn: &Connection,
    task_id: Option<&str>,
    from_ts: Option<i64>,
    to_ts: Option<i64>,
    limit: u32,
) -> AppResult<Vec<AuditRecord>> {
    let mut sql = String::from(
        "SELECT ts, level, operation, target, result, operator, task_id, details
         FROM audit_logs WHERE 1=1",
    );
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if task_id.is_some() {
        sql.push_str(" AND task_id = ?");
        params_vec.push(Box::new(task_id.map(|s| s.to_string())));
    }
    if from_ts.is_some() {
        sql.push_str(" AND ts >= ?");
        params_vec.push(Box::new(from_ts));
    }
    if to_ts.is_some() {
        sql.push_str(" AND ts <= ?");
        params_vec.push(Box::new(to_ts));
    }
    sql.push_str(" ORDER BY ts DESC LIMIT ?");
    params_vec.push(Box::new(limit));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        params_vec.iter().map(|b| b.as_ref()).collect::<Vec<_>>().as_slice(),
        |r| {
            let level_str: String = r.get(1)?;
            let level = match level_str.as_str() {
                "Debug" => LogLevel::Debug,
                "Warn" => LogLevel::Warn,
                "Error" => LogLevel::Error,
                _ => LogLevel::Info,
            };
            Ok(AuditRecord {
                ts: r.get(0)?,
                level,
                operation: r.get(2)?,
                target: r.get(3)?,
                result: r.get(4)?,
                operator: r.get(5)?,
                task_id: r.get(6)?,
                details: r.get(7)?,
            })
        },
    )?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn whoami() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_and_query_roundtrip() {
        let conn = crate::infra::store::sqlite::open_db().unwrap();
        log_info(&conn, "test_op", "C:\\test", "ok", Some("task-1")).unwrap();
        let rows = query(&conn, Some("task-1"), None, None, 10).unwrap();
        assert!(rows.iter().any(|r| r.operation == "test_op"));
    }

    #[test]
    fn log_details_roundtrip() {
        let conn = crate::infra::store::sqlite::open_db().unwrap();
        let details = serde_json::json!({
            "tool": "Maven", "dir_type": "Dependency", "confirm": true,
            "removed_files": 3, "removed_bytes": 4096, "failed_files": 1,
        });
        log_info_details(&conn, "dir_clear", "C:\\t", "ok", &details).unwrap();
        let rows = query(&conn, None, None, None, 5).unwrap();
        let hit = rows
            .iter()
            .find(|r| r.operation == "dir_clear" && r.target == "C:\\t")
            .expect("dir_clear record must exist");
        let back: serde_json::Value = serde_json::from_str(hit.details.as_deref().unwrap()).unwrap();
        assert_eq!(back["tool"], "Maven");
        assert_eq!(back["failed_files"], 1);
    }
}