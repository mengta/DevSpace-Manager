//! Safety guard chain for destructive directory operations (T1-04).
//!
//! Every `dir_clear` request passes six checks before any deletion happens:
//! normalize → absolute → ownership → protected paths → DirType permission →
//! execute. The frontend button is display guidance only; this chain is the
//! actual safety boundary (R1-01..R1-07, NFR-03).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::domain::models::{DirType, ToolType};

use crate::error::{AppError, AppResult};

/// One ownership entry: a normalized tool directory path from the spec table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedEntry {
    pub path: String,
    pub tool: ToolType,
    pub dir_type: DirType,
}

/// Verdict of the guard chain for a `dir_clear` request.
#[derive(Debug, Clone)]
pub struct GuardDecision {
    pub tool: ToolType,
    pub dir_type: DirType,
    /// Normalized path to operate on (separator, case and `..` resolved).
    pub normalized_path: String,
}

/// Normalize a Windows path (R1-01): unify separators, fold `.`/`..`,
/// uppercase the drive letter. Returns `None` for relative paths, UNC paths
/// or anything that escapes its drive root — such paths can never be owned
/// by a tool spec and are rejected by the chain.
pub(crate) fn normalize_windows_path(raw: &str) -> Option<String> {
    let p = raw.trim().replace('/', "\\");
    if p.is_empty() {
        return None;
    }
    let mut drive: Option<String> = None;
    let mut comps: Vec<&str> = Vec::new();
    for comp in p.split('\\').filter(|c| !c.is_empty()) {
        match comp {
            "." => {}
            ".." => {
                // Popping past the root (drive present, empty stack) is an
                // escape attempt — reject instead of wrapping around.
                if comps.pop().is_none() {
                    return None;
                }
            }
            other => {
                if drive.is_none() && other.len() == 2 && other.as_bytes()[1] == b':' {
                    drive = Some(other.to_uppercase());
                } else {
                    comps.push(other);
                }
            }
        }
    }
    let drive = drive?;
    if comps.is_empty() {
        Some(format!("{}\\", drive))
    } else {
        Some(format!("{}\\{}", drive, comps.join("\\")))
    }
}

/// Build the ownership index from the effective tool spec table (current OS).
///
/// Source set (design decision 4, batch-3 version): ALL resolver sources
/// (env / probe / default) unioned and deduplicated — a user who migrated
/// the cache elsewhere still has cleanable residue at the default location.
pub fn build_ownership_index() -> Vec<OwnedEntry> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    let os = crate::domain::scanner::specs::current_os();
    for tool_spec in crate::domain::scanner::specs::load().tools {
        if tool_spec.os != os {
            continue;
        }
        let Ok(tool) = serde_json::from_str::<ToolType>(&format!("\"{}\"", tool_spec.tool))
        else {
            continue;
        };
        for dir_spec in &tool_spec.dirs {
            let input = crate::domain::scanner::resolver::TieredInput::from(dir_spec);
            for (path, _source) in
                crate::domain::scanner::resolver::resolve_all_sources_input(input)
            {
                let Some(norm) = normalize_windows_path(&path.to_string_lossy()) else {
                    continue;
                };
                if seen.insert(norm.clone()) {
                    out.push(OwnedEntry {
                        path: norm,
                        tool,
                        dir_type: parse_dir_type(&dir_spec.dir_type),
                    });
                }
            }
        }
    }
    out
}

fn parse_dir_type(s: &str) -> DirType {
    match s {
        "Dependency" => DirType::Dependency,
        "Data" => DirType::Data,
        _ => DirType::Cache,
    }
}

fn is_same_or_under(path: &str, root: &str) -> bool {
    path == root || path.starts_with(&format!("{}\\", root))
}

/// Run the read-only guard steps (normalize → ownership → protected paths)
/// WITHOUT the DirType permission gate. Used by cleanup previews, which may
/// look at Dependency/Data targets to explain why they are not cleanable.
pub fn check_readonly(
    raw_path: &str,
    protected_paths: &[String],
    owned: &[OwnedEntry],
) -> AppResult<GuardDecision> {
    // Step 1+2: normalize; a None result is a relative/UNC/escaping path.
    let Some(normalized) = normalize_windows_path(raw_path) else {
        return Err(AppError::SafetyRejected(format!("路径不是合法的绝对盘符路径: {}", raw_path)));
    };

    // Step 3: ownership — the request must resolve to a known tool directory.
    // Multiple hits resolve to the most specific (longest) owner.
    let hit = owned
        .iter()
        .filter(|e| is_same_or_under(&normalized, &e.path))
        .max_by_key(|e| e.path.len())
        .ok_or_else(|| {
            AppError::SafetyRejected(format!("路径不属于任何已配置的开发工具目录: {}", normalized))
        })?;

    // Step 4: protected paths — never operate on or under a protected root.
    for p in protected_paths {
        if let Some(norm) = normalize_windows_path(p) {
            if is_same_or_under(&normalized, &norm) {
                return Err(AppError::SafetyRejected(format!("路径位于保护名单内: {}", norm)));
            }
        }
    }

    Ok(GuardDecision {
        tool: hit.tool,
        dir_type: hit.dir_type,
        normalized_path: normalized,
    })
}

/// Run the full guard chain against a pre-built ownership index.
pub fn check_with(
    raw_path: &str,
    confirm: Option<bool>,
    protected_paths: &[String],
    owned: &[OwnedEntry],
) -> AppResult<GuardDecision> {
    let decision = check_readonly(raw_path, protected_paths, owned)?;

    // Step 5: DirType permission (R1-04/05/06).
    match decision.dir_type {
        DirType::Data => {
            return Err(AppError::SafetyRejected(format!(
                "{} 的数据目录禁止清空（可能包含不可恢复的数据）",
                format!("{:?}", decision.tool)
            )));
        }
        DirType::Dependency => {
            if confirm != Some(true) {
                return Err(AppError::SafetyRejected(
                    "该目录是依赖目录，清空后需重新下载依赖，必须二次确认（confirm=true）".into(),
                ));
            }
        }
        DirType::Cache => {}
    }

    Ok(decision)
}

/// Production entry point: guard chain with the live ownership index.
pub fn check_dir_clear(
    raw_path: &str,
    confirm: Option<bool>,
    protected_paths: &[String],
) -> AppResult<GuardDecision> {
    let owned = build_ownership_index();
    check_with(raw_path, confirm, protected_paths, &owned)
}

/// The guard never touches the filesystem itself; this helper normalizes a
/// directory for execution and verifies it still exists.
pub(crate) fn ensure_exists(normalized: &str) -> AppResult<PathBuf> {
    let dir = Path::new(normalized);
    if !dir.is_dir() {
        return Err(AppError::SafetyRejected(format!("目录不存在: {}", normalized)));
    }
    Ok(dir.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, tool: ToolType, dir_type: DirType) -> OwnedEntry {
        OwnedEntry { path: path.to_string(), tool, dir_type }
    }

    // ── normalize (R1-01) ────────────────────────────────────────────────
    #[test]
    fn normalize_folds_dot_components_and_separators() {
        assert_eq!(
            normalize_windows_path("C:/Users/X/./cache/../m2"),
            Some("C:\\Users\\X\\m2".into())
        );
    }

    #[test]
    fn normalize_uppercases_drive_letter() {
        assert_eq!(normalize_windows_path("c:\\m2"), Some("C:\\m2".into()));
        assert_eq!(normalize_windows_path("d:/cache"), Some("D:\\cache".into()));
    }

    #[test]
    fn normalize_rejects_relative_unc_and_escapes() {
        assert_eq!(normalize_windows_path("relative\\path"), None);
        assert_eq!(normalize_windows_path(""), None);
        assert_eq!(normalize_windows_path("\\\\server\\share"), None);
        assert_eq!(normalize_windows_path("C:\\.."), None, "must not escape the drive root");
        assert_eq!(normalize_windows_path("C:\\a\\..\\..\\b"), None);
    }

    #[test]
    fn normalize_keeps_drive_root() {
        assert_eq!(normalize_windows_path("C:\\"), Some("C:\\".into()));
        assert_eq!(normalize_windows_path("c:\\a\\..\\"), Some("C:\\".into()));
    }

    // ── ownership (R1-02) ────────────────────────────────────────────────
    #[test]
    fn ownership_exact_match_and_subpath() {
        // Cache-typed owner: no confirm gate interferes with ownership checks.
        let owned = vec![entry("C:\\Users\\X\\.cargo\\registry", ToolType::Cargo, DirType::Cache)];
        // Exact match.
        let d = check_with("C:\\Users\\X\\.cargo\\registry", None, &[], &owned).unwrap();
        assert_eq!(d.tool, ToolType::Cargo);
        // Sub-path is owned by the same entry.
        let d = check_with("C:\\Users\\X\\.cargo\\registry\\cache\\v6", None, &[], &owned).unwrap();
        assert_eq!(d.tool, ToolType::Cargo);
    }

    #[test]
    fn ownership_miss_is_rejected() {
        let owned = vec![entry("C:\\Users\\X\\.m2\\repository", ToolType::Maven, DirType::Dependency)];
        let err = check_with("C:\\Users\\X\\other", None, &[], &owned).unwrap_err();
        assert_eq!(err.code(), "SAFETY_REJECTED");
        // A similarly-named sibling must NOT match: prefix must end at \.
        let err = check_with("C:\\Users\\X\\.m2\\repository2", None, &[], &owned).unwrap_err();
        assert_eq!(err.code(), "SAFETY_REJECTED");
    }

    #[test]
    fn ownership_longest_hit_wins() {
        let owned = vec![
            entry("C:\\Users\\X\\.cargo", ToolType::Cargo, DirType::Cache),
            entry("C:\\Users\\X\\.cargo\\registry", ToolType::Cargo, DirType::Cache),
        ];
        let d = check_with("C:\\Users\\X\\.cargo\\registry\\cache", None, &[], &owned).unwrap();
        assert_eq!(d.normalized_path, "C:\\Users\\X\\.cargo\\registry\\cache");
        // Longest owned entry path among hits is the most specific owner;
        // with both entries Cache the decision tool is identical either way.
    }

    #[test]
    fn ownership_union_covers_env_override_and_default() {
        // Two Cache entries from two sources: the request hits either.
        let owned = vec![
            entry("D:\\cargo-home", ToolType::Cargo, DirType::Cache),
            entry("C:\\Users\\X\\.cargo\\registry", ToolType::Cargo, DirType::Cache),
        ];
        assert!(check_with("D:\\cargo-home\\x", None, &[], &owned).is_ok());
        assert!(check_with("C:\\Users\\X\\.cargo\\registry\\x", None, &[], &owned).is_ok());
    }

    // ── protected paths (R1-03) ──────────────────────────────────────────
    #[test]
    fn protected_blocks_equal_and_below() {
        // The protected request must first be OWNED, so the protection check
        // (step 4) is what rejects it rather than ownership (step 3).
        let owned = vec![entry("C:\\t\\dir", ToolType::Cargo, DirType::Cache)];
        let protected = vec!["C:\\t".to_string()];
        for req in ["C:\\t\\dir", "C:\\t\\dir\\sub"] {
            let err = check_with(req, None, &protected, &owned).unwrap_err();
            assert_eq!(err.code(), "SAFETY_REJECTED");
            assert!(err.message().contains("保护名单"));
        }
        // Unrelated path passes protection (then fails ownership later).
        let err = check_with("D:\\cache", None, &protected, &owned).unwrap_err();
        assert!(err.message().contains("不属于"), "protection must not swallow ownership errors");
    }

    // ── DirType permission (R1-04/05/06) ─────────────────────────────────
    fn matrix_owned(dir_type: DirType) -> Vec<OwnedEntry> {
        vec![entry("C:\\t\\dir", ToolType::Maven, dir_type)]
    }

    #[test]
    fn permission_cache_allows_without_confirm() {
        for confirm in [None, Some(false), Some(true)] {
            let d = check_with("C:\\t\\dir", confirm, &[], &matrix_owned(DirType::Cache)).unwrap();
            assert_eq!(d.dir_type, DirType::Cache);
        }
    }

    #[test]
    fn permission_dependency_requires_confirm_true() {
        for confirm in [None, Some(false)] {
            let err =
                check_with("C:\\t\\dir", confirm, &[], &matrix_owned(DirType::Dependency)).unwrap_err();
            assert_eq!(err.code(), "SAFETY_REJECTED");
            assert!(err.message().contains("二次确认"));
        }
        let d = check_with("C:\\t\\dir", Some(true), &[], &matrix_owned(DirType::Dependency)).unwrap();
        assert_eq!(d.dir_type, DirType::Dependency);
    }

    #[test]
    fn permission_data_always_rejected() {
        for confirm in [None, Some(false), Some(true)] {
            let err = check_with("C:\\t\\dir", confirm, &[], &matrix_owned(DirType::Data)).unwrap_err();
            assert_eq!(err.code(), "SAFETY_REJECTED");
            assert!(err.message().contains("禁止清空"), "confirm=true must NOT bypass Data refusal");
        }
    }

    // ── live ownership index sanity ──────────────────────────────────────
    // Windows-only: unix spec paths carry no drive letter and are out of
    // scope for the dir_clear chain.
    #[cfg(windows)]
    #[test]
    fn live_index_is_built_and_normalized() {
        let index = build_ownership_index();
        assert!(!index.is_empty(), "the built-in spec must yield entries");
        for e in &index {
            assert!(e.path.starts_with(|c: char| c.is_ascii_uppercase()),
                "entry must be normalized with an uppercase drive: {}", e.path);
        }
    }
}