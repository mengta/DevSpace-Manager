//! Batch cleanup executor (T2-05, R2-03/R2-04/R2-06/R2-08).
//!
//! Single and batch cleanups share one entry point (a single item is a
//! one-element list). Items run serially; a failure/skip never aborts the
//! rest. Every item independently passes the guard chain and writes its own
//! audit record — the frontend button is display guidance only (NFR-03).

use rusqlite::Connection;

use crate::domain::cleanup::CleanupReport;
use crate::domain::cleanup::guard;
use crate::domain::cleanup::preview::{request_risk, report_summary};
use crate::domain::models::{
    CleanupItemReport, CleanupItemStatus, CleanupRequest, RiskLevel, ToolType,
};
use crate::error::{AppError, AppResult};

/// Behaviour switches for the executor. The `cleanup_execute` command skips
/// statistically-incomplete targets (decision 14: never clean what we cannot
/// measure); the legacy `env_cleanup` keeps its original behaviour.
#[derive(Debug, Clone, Copy)]
pub struct ExecuteOptions {
    pub skip_incomplete: bool,
}

impl ExecuteOptions {
    pub fn batch() -> Self {
        Self { skip_incomplete: true }
    }

    pub fn legacy() -> Self {
        Self { skip_incomplete: false }
    }
}

/// Batch entry point. Empty lists are a parameter error (SAFETY_REJECTED).
pub fn execute_batch(
    conn: &Connection,
    protected: &[String],
    requests: &[CleanupRequest],
    opts: ExecuteOptions,
) -> AppResult<Vec<CleanupItemReport>> {
    if requests.is_empty() {
        return Err(AppError::SafetyRejected("清理项列表为空".into()));
    }
    // Serial execution (decision 6): deletion is IO-heavy and items may share
    // parent directories or tool processes — parallelism buys nothing and
    // makes audit order unpredictable.
    Ok(requests.iter().map(|req| execute_item(conn, protected, req, opts)).collect())
}

fn skipped(
    conn: &Connection,
    req: &CleanupRequest,
    path: String,
    risk: RiskLevel,
    strategy: &str,
    reason: String,
) -> CleanupItemReport {
    audit(conn, req.tool, &path, "skipped", &reason, risk, None);
    CleanupItemReport {
        tool: req.tool,
        path,
        status: CleanupItemStatus::Skipped,
        strategy: strategy.to_string(),
        risk_level: risk,
        report: None,
        skip_reason: Some(reason),
    }
}

/// Write the per-item audit record (R2-04/NFR-08). A failed audit write must
/// not mask the cleanup result — it only warns.
fn audit(
    conn: &Connection,
    tool: ToolType,
    path: &str,
    result: &str,
    reason: &str,
    risk: RiskLevel,
    report: Option<&CleanupReport>,
) {
    let details = serde_json::json!({
        "tool": format!("{:?}", tool),
        "risk": format!("{:?}", risk),
        "result": result,
        "reason": reason,
        "removed_files": report.map(|r| r.removed_files),
        "removed_bytes": report.map(|r| r.removed_bytes),
        "failed_files": report.map(|r| r.failed_files),
        "external_interference": report.map(|r| r.external_interference),
    });
    if let Err(e) = crate::domain::audit::logger::log_info_details(
        conn, "cleanup_execute", path, result, &details,
    ) {
        tracing::warn!("cleanup_execute audit write failed: {e}");
    }
}

/// Execute one cleanup request: guard chain → risk gate → incomplete-stats
/// gate → strategy execution → per-item audit (R2-04/NFR-08).
pub fn execute_item(
    conn: &Connection,
    protected: &[String],
    req: &CleanupRequest,
    opts: ExecuteOptions,
) -> CleanupItemReport {
    let owned = guard::build_ownership_index();
    let raw = req.path.clone().or_else(|| {
        crate::domain::cleanup::cache_dirs(req.tool)
            .into_iter()
            .next()
            .map(|p| p.to_string_lossy().to_string())
    });
    let Some(raw) = raw else {
        return skipped(conn, req, String::new(), RiskLevel::Data, "-", "该工具未配置清理目录".into());
    };

    // Guard steps 1-4 (normalize/ownership/protected). The DirType permission
    // gate is applied explicitly below so skips (not errors) surface per item.
    let decision = match guard::check_readonly(&raw, protected, &owned) {
        Ok(d) => d,
        Err(e) => {
            return skipped(conn, req, raw, RiskLevel::Data, "-", e.message());
        }
    };
    let risk = request_risk(decision.dir_type, spec_risk_override(req.tool));
    let strategy = strategy_of(req.tool);

    // Data dirs are never cleaned (R1-04; also the R3-11 second filter that
    // keeps Dependency templates out of cleanup dir sets).
    if decision.dir_type == crate::domain::models::DirType::Data {
        return skipped(conn, req, decision.normalized_path, risk, &strategy, "数据目录禁止清理".into());
    }

    // Dependency-level items need the strong confirmation (R1-06, AC2-6).
    if risk == RiskLevel::Dependency && !req.confirm {
        return skipped(
            conn,
            req,
            decision.normalized_path,
            risk,
            &strategy,
            "依赖目录清理需二次确认（confirm=true）".into(),
        );
    }

    // Never clean what we cannot measure (decision 14, R1-11).
    if opts.skip_incomplete && !scan_completed(conn, &decision.normalized_path) {
        return skipped(
            conn,
            req,
            decision.normalized_path,
            risk,
            &strategy,
            "目录统计不完整，已跳过".into(),
        );
    }

    // Execute all configured strategies for the tool, aggregated.
    match crate::domain::scanner::specs::cleanup_tool(req.tool) {
        Ok(report) => {
            audit(conn, req.tool, &decision.normalized_path, "ok", "", risk, Some(&report));
            CleanupItemReport {
                tool: req.tool,
                path: decision.normalized_path,
                status: CleanupItemStatus::Success,
                strategy,
                risk_level: risk,
                report: Some(report),
                skip_reason: None,
            }
        }
        Err(e) => {
            audit(conn, req.tool, &decision.normalized_path, "failed", &e.message(), risk, None);
            CleanupItemReport {
                tool: req.tool,
                path: decision.normalized_path,
                status: CleanupItemStatus::Failed,
                strategy,
                risk_level: risk,
                report: None,
                skip_reason: Some(e.message()),
            }
        }
    }
}

/// Risk override carried by the tool's spec cleanups (R2-06): the first
/// declared override wins.
fn spec_risk_override(tool: ToolType) -> Option<&'static str> {
    // The loaded spec is owned locally, so the override is leaked into a
    // tiny static cache for the duration of the call — a simpler, safe
    // alternative would thread the value through, but the spec risk values
    // are a fixed set of three literals.
    let name = format!("{:?}", tool);
    let os = crate::domain::scanner::specs::current_os();
    let found = crate::domain::scanner::specs::load()
        .tools
        .into_iter()
        .find(|s| s.tool == name && s.os == os)
        .and_then(|s| s.cleanups.into_iter().find_map(|c| c.risk));
    match found.as_deref() {
        Some("safe") => Some("safe"),
        Some("dependency") => Some("dependency"),
        Some("data") => Some("data"),
        _ => None,
    }
}

/// Strategy descriptor for reporting.
fn strategy_of(tool: ToolType) -> String {
    let name = format!("{:?}", tool);
    let os = crate::domain::scanner::specs::current_os();
    crate::domain::scanner::specs::load()
        .tools
        .into_iter()
        .find(|s| s.tool == name && s.os == os)
        .map(|s| {
            s.cleanups
                .iter()
                .map(|c| match c.strategy.as_str() {
                    "shell" => {
                        format!("shell:{}", c.action_id.as_deref().unwrap_or("?"))
                    }
                    other => format!("{}({:?})", other, c.max_age_days),
                })
                .collect::<Vec<_>>()
                .join("+")
        })
        .unwrap_or_else(|| "-".into())
}

/// Read the persisted scan status for a path; rows absent from the cache are
/// treated as complete (the cache is a best-effort snapshot).
fn scan_completed(conn: &Connection, path: &str) -> bool {
    conn.query_row(
        "SELECT scan_status FROM scan_cache WHERE path = ?1",
        [path],
        |r| r.get::<_, String>(0),
    )
    .map(|s| s == "Completed")
    .unwrap_or(true)
}

/// Human-readable summary of the first item report (env_cleanup compat).
pub fn first_item_summary(reports: &[CleanupItemReport]) -> String {
    match reports.first() {
        Some(item) => {
            if let Some(r) = &item.report {
                report_summary(r)
            } else if let Some(reason) = &item.skip_reason {
                format!("{}：{}", format!("{:?}", item.status), reason)
            } else {
                format!("{:?}", item.status)
            }
        }
        None => String::new(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn mem_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::infra::store::sqlite::run_migrations(&conn).unwrap();
        conn
    }

    fn expand(s: &str) -> String {
        crate::domain::cleanup::expand_vars(s)
    }

    #[test]
    fn empty_batch_is_rejected() {
        let conn = mem_conn();
        let err = execute_batch(&conn, &[], &[], ExecuteOptions::batch())
            .expect_err("empty list must be a parameter error");
        assert_eq!(err.code(), "SAFETY_REJECTED");
        assert!(err.message().contains("清理项列表为空"));
    }

    #[test]
    fn data_dirs_are_skipped_regardless_of_confirm() {
        let conn = mem_conn();
        let protected: Vec<String> = Vec::new();
        // The WSL spec entry is DirType::Data (design 2.3.2 / R1-04).
        let wsl_path = expand(
            "%LOCALAPPDATA%\\Packages\\CanonicalGroupLimited.UbuntuonWindows_79rhkp1fndgsc\\LocalState",
        );
        for confirm in [false, true] {
            let req = CleanupRequest { tool: ToolType::Wsl, path: Some(wsl_path.clone()), confirm };
            let report = execute_item(&conn, &protected, &req, ExecuteOptions::batch());
            assert_eq!(report.status, CleanupItemStatus::Skipped, "confirm={} must still skip", confirm);
            assert!(report.skip_reason.as_deref().unwrap().contains("数据目录禁止清理"));
            assert_eq!(report.risk_level, RiskLevel::Data);
        }
    }

    #[test]
    fn dependency_without_confirm_is_skipped() {
        let conn = mem_conn();
        let protected: Vec<String> = Vec::new();
        // Maven's spec entry is DirType::Dependency (R1-06 / AC2-6).
        let maven_path = expand("%USERPROFILE%\\.m2\\repository");
        let req = CleanupRequest { tool: ToolType::Maven, path: Some(maven_path), confirm: false };
        let report = execute_item(&conn, &protected, &req, ExecuteOptions::batch());
        assert_eq!(report.status, CleanupItemStatus::Skipped);
        assert!(report.skip_reason.as_deref().unwrap().contains("二次确认"));
        assert_eq!(report.risk_level, RiskLevel::Dependency);
    }

    #[test]
    fn unowned_paths_are_skipped_not_errors() {
        let conn = mem_conn();
        let protected: Vec<String> = Vec::new();
        let req = CleanupRequest {
            tool: ToolType::Maven,
            path: Some("C:\\not\\a\\tool\\directory".into()),
            confirm: true,
        };
        let report = execute_item(&conn, &protected, &req, ExecuteOptions::batch());
        assert_eq!(report.status, CleanupItemStatus::Skipped);
        assert!(report.skip_reason.as_deref().unwrap().contains("不属于"));
    }

    #[test]
    fn protected_paths_are_skipped() {
        let conn = mem_conn();
        // Protect a path ABOVE the Maven repository: the guard chain must
        // refuse before anything runs.
        let protected = vec![expand("%USERPROFILE%\\.m2")];
        let maven_path = expand("%USERPROFILE%\\.m2\\repository");
        let req = CleanupRequest { tool: ToolType::Maven, path: Some(maven_path), confirm: true };
        let report = execute_item(&conn, &protected, &req, ExecuteOptions::batch());
        assert_eq!(report.status, CleanupItemStatus::Skipped);
        assert!(report.skip_reason.as_deref().unwrap().contains("保护名单"));
    }

    #[test]
    fn items_run_serially_and_failures_do_not_abort() {
        let conn = mem_conn();
        let protected: Vec<String> = Vec::new();
        // Item 1: unowned path (skipped); item 2: Maven dependency without
        // confirm (skipped); item 3: unknown cleanup for a cache-only tool.
        // The batch must return three independent reports.
        let requests = vec![
            CleanupRequest {
                tool: ToolType::Maven,
                path: Some("C:\\not\\a\\tool\\directory".into()),
                confirm: true,
            },
            CleanupRequest {
                tool: ToolType::Maven,
                path: Some(expand("%USERPROFILE%\\.m2\\repository")),
                confirm: false,
            },
            CleanupRequest { tool: ToolType::Cargo, path: None, confirm: true },
        ];
        let reports =
            execute_batch(&conn, &protected, &requests, ExecuteOptions::batch()).unwrap();
        assert_eq!(reports.len(), 3, "every item gets its own report");
        assert_eq!(reports[0].status, CleanupItemStatus::Skipped);
        assert_eq!(reports[1].status, CleanupItemStatus::Skipped);
        assert!(matches!(reports[2].status, CleanupItemStatus::Failed | CleanupItemStatus::Success),
            "cargo path resolves to a real cleanup attempt: {:?}", reports[2]);
        // Each item audited independently (R2-04).
        let rows = crate::domain::audit::logger::query(&conn, None, None, None, 20).unwrap();
        let audited: Vec<_> = rows.iter().filter(|r| r.operation == "cleanup_execute").collect();
        assert!(audited.len() >= 3, "each item writes its own audit record");
    }
}