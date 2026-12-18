//! Read-only cleanup preview (T2-04, R2-01): compute what a cleanup WOULD
//! do — file count, estimated bytes, risk level — without touching the
//! directory. Data-level and missing dirs yield `allowed=false` with a
//! reason instead of an error.

use std::path::Path;

use crate::domain::cleanup::actions::lookup_shell_action;
use crate::domain::cleanup::guard::{build_ownership_index, check_readonly};
use crate::domain::cleanup::{cache_dirs, expand_vars, CleanupReport};
use crate::domain::models::{DirType, RiskLevel, ToolType};

/// Default DirType → RiskLevel mapping (R2-05, design 2.3.2 table). Spec
/// `risk` overrides may only make the level stricter, never lower it.
pub fn risk_of(dir_type: DirType) -> RiskLevel {
    match dir_type {
        DirType::Cache => RiskLevel::Safe,
        DirType::Dependency => RiskLevel::Dependency,
        DirType::Data => RiskLevel::Data,
    }
}

/// Parse the risk override carried by a spec entry (`None` keeps the
/// DirType default). Upgrades only: Cache can never go below Safe (already
/// lowest), Data can never be lowered (validated at import time, R2-05).
pub fn effective_risk(dir_type: DirType, risk_override: Option<&str>) -> RiskLevel {
    match risk_override {
        Some("safe") if dir_type == DirType::Cache => RiskLevel::Safe,
        Some("dependency") if dir_type == DirType::Cache => RiskLevel::Dependency,
        Some("data") => RiskLevel::Data,
        _ => risk_of(dir_type),
    }
}

/// Compute the cleanup preview for a tool (or an explicit directory).
///
/// `timeout_secs` bounds the read-only size statistics; `protected_paths`
/// is the user's protection list. Pure computation, no writes.
pub fn preview(
    tool: ToolType,
    path: Option<String>,
    protected_paths: &[String],
    timeout_secs: u64,
) -> crate::domain::models::CleanupPreview {
    use crate::domain::models::CleanupPreview;

    let owned = build_ownership_index();
    let target: Option<String> = path.or_else(|| {
        cache_dirs(tool)
            .into_iter()
            .next()
            .map(|p| p.to_string_lossy().to_string())
    });
    let Some(raw) = target else {
        return CleanupPreview {
            tool,
            path: String::new(),
            exists: false,
            file_count: 0,
            estimated_bytes: 0,
            risk_level: RiskLevel::Safe,
            allowed: false,
            reason: Some("该工具未配置清理目录".into()),
        };
    };

    // Read-only guard steps (normalize/ownership/protected). The DirType
    // permission gate is deliberately NOT applied here: previews may look
    // at Dependency targets to explain the strong-confirm requirement, and
    // Data targets to explain why they are forbidden (AC2-2).
    let decision = match check_readonly(&raw, protected_paths, &owned) {
        Ok(d) => d,
        Err(e) => {
            return CleanupPreview {
                tool,
                path: raw,
                exists: false,
                file_count: 0,
                estimated_bytes: 0,
                risk_level: RiskLevel::Data,
                allowed: false,
                reason: Some(e.message()),
            };
        }
    };

    let risk = risk_of(decision.dir_type);
    if risk == RiskLevel::Data {
        return CleanupPreview {
            tool,
            path: decision.normalized_path.clone(),
            exists: Path::new(&decision.normalized_path).is_dir(),
            file_count: 0,
            estimated_bytes: 0,
            risk_level: risk,
            allowed: false,
            reason: Some("工具数据目录禁止清理".into()),
        };
    }

    let dir_path = Path::new(&decision.normalized_path);
    if !dir_path.is_dir() {
        return CleanupPreview {
            tool,
            path: decision.normalized_path,
            exists: false,
            file_count: 0,
            estimated_bytes: 0,
            risk_level: risk,
            allowed: false,
            reason: Some("目录未生成".into()),
        };
    }

    // Read-only statistics: never writes to the target directory.
    let outcome = crate::infra::fs::size::dir_stats_sync(dir_path, timeout_secs);
    CleanupPreview {
        tool,
        path: decision.normalized_path,
        exists: true,
        file_count: outcome.file_count,
        estimated_bytes: outcome.size_bytes,
        risk_level: risk,
        allowed: true,
        reason: None,
    }
}

/// Convenience for batch flows (T2-05): the risk level of a cleanup request
/// combining the guard verdict with the spec's risk override (if any).
pub fn request_risk(
    decision_dir_type: DirType,
    cleanup_risk_override: Option<&str>,
) -> RiskLevel {
    effective_risk(decision_dir_type, cleanup_risk_override)
}

/// Format an item report summary line (used by env_cleanup compatibility).
pub fn report_summary(report: &CleanupReport) -> String {
    let mut line = format!("删除 {} 个文件，释放 {} 字节", report.removed_files, report.removed_bytes);
    if report.failed_files > 0 {
        line.push_str(&format!("（{} 个失败）", report.failed_files));
    }
    if report.external_interference {
        line.push_str("（外部变更干扰，差值不可信）");
    }
    if report.measured_before_bytes.is_none() && report.mode.starts_with("shell:") {
        line.push_str("（无法度量字节）");
    }
    if let Some(id) = report.mode.strip_prefix("shell:") {
        if let Some(a) = lookup_shell_action(id) {
            line = format!(
                "{} → 删除 {} 字节",
                format!("{} {}", a.exe, a.args.join(" ")),
                report.removed_bytes
            );
            if report.failed_files > 0 {
                line.push_str(&format!("（{} 个失败）", report.failed_files));
            }
            if report.external_interference {
                line.push_str("（外部变更干扰）");
            }
        }
    }
    line
}


#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, tool: ToolType, dir_type: DirType) -> crate::domain::cleanup::guard::OwnedEntry {
        crate::domain::cleanup::guard::OwnedEntry {
            path: path.to_string(),
            tool,
            dir_type,
        }
    }

    #[test]
    fn risk_of_maps_dir_type_defaults() {
        assert_eq!(risk_of(DirType::Cache), RiskLevel::Safe);
        assert_eq!(risk_of(DirType::Dependency), RiskLevel::Dependency);
        assert_eq!(risk_of(DirType::Data), RiskLevel::Data);
    }

    #[test]
    fn effective_risk_allows_upgrade_only() {
        // Cache → Dependency upgrade is allowed (stricter).
        assert_eq!(effective_risk(DirType::Cache, Some("dependency")), RiskLevel::Dependency);
        // Cache → data upgrade allowed.
        assert_eq!(effective_risk(DirType::Cache, Some("data")), RiskLevel::Data);
        // Cache can never go below Safe (it already is the lowest).
        assert_eq!(effective_risk(DirType::Cache, Some("safe")), RiskLevel::Safe);
        // Unknown override keeps the default.
        assert_eq!(effective_risk(DirType::Cache, Some("weird")), RiskLevel::Safe);
    }

    #[test]
    fn report_summary_formats_counts_and_notes() {
        let mut report = CleanupReport {
            mode: "delete_stale (>30d)".into(),
            removed_files: 7,
            removed_bytes: 4096,
            failed_files: 2,
            output: String::new(),
            external_interference: true,
            measured_before_bytes: None,
            measured_after_bytes: None,
        };
        let line = report_summary(&report);
        assert!(line.contains("7 个文件"), "{line}");
        assert!(line.contains("2 个失败"), "{line}");
        assert!(line.contains("外部变更干扰"), "{line}");

        // Shell action summaries resolve the whitelisted command.
        report.mode = "shell:npm_cache_clean".into();
        report.external_interference = false;
        report.failed_files = 0;
        let line = report_summary(&report);
        assert!(line.contains("npm cache clean --force"), "{line}");
    }
}