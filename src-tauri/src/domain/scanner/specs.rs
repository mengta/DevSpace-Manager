use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::domain::cleanup::actions::MeasureSource;
use crate::domain::cleanup::{cache_dirs, delete_stale_in, expand_vars, CleanupReport};
use crate::error::{AppError, AppResult};

/// Built-in default spec, used when no user/server override exists.
const BUILTIN: &str = include_str!("tool_specs.json");

/// One managed directory inside a tool spec.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDirSpec {
    /// "Cache" | "Dependency" | "Data".
    pub dir_type: String,
    /// Path template with %VAR% placeholders (expanded at scan time).
    pub path: String,
    #[serde(default)]
    pub env_override: Option<String>,
    #[serde(default)]
    pub config_key: Option<String>,
    /// Risk override ("safe" | "dependency" | "data"); default derives from
    /// `dir_type`. Data entries may never downgrade (validate rule 3, R2-05).
    #[serde(default)]
    pub risk: Option<String>,
    /// Probe whitelist reference for the batch-3 resolver (T2-01 registry).
    #[serde(default)]
    pub probe_id: Option<String>,
}

/// Cleanup policy for a tool's caches (server-tunable). A tool may declare
/// several policies; they run in order and their results are aggregated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCleanup {
    /// "delete_stale" | "shell".
    pub strategy: String,
    #[serde(default)]
    pub max_age_days: Option<u32>,
    /// Legacy free-form shell command. Shell strategies MUST reference an
    /// `action_id` instead — carrying this field fails validation (R2-07):
    /// imported specs can never inject arbitrary commands.
    #[serde(default)]
    pub shell: Option<String>,
    /// Built-in action registry reference, required for strategy == "shell".
    #[serde(default)]
    pub action_id: Option<String>,
    /// Risk override ("safe" | "dependency" | "data") for delete_stale
    /// strategies (R2-06: carried down with the spec).
    #[serde(default)]
    pub risk: Option<String>,
    /// Directory overrides for delete_stale. When absent, the tool's
    /// `Cache`-type managed directories are used. Supports %VAR% templates —
    /// lets pure-cleanup tools (e.g. %TEMP%) stay out of the scan/migration
    /// pipeline entirely.
    #[serde(default)]
    pub dirs: Option<Vec<String>>,
}

/// Spec for one development tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    /// ToolType variant name, e.g. "Maven".
    pub tool: String,
    /// Target OS for this spec, e.g. "windows".
    pub os: String,
    pub display_name: String,
    #[serde(default)]
    pub executable: Option<String>,
    #[serde(default)]
    pub supports_official_config: bool,
    #[serde(default)]
    pub dirs: Vec<ToolDirSpec>,
    /// Shell that applies environment changes for this tool.
    #[serde(default)]
    pub env_setup_shell: Option<String>,
    /// Shell that verifies the tool still works (run after migration).
    #[serde(default)]
    pub verify_shell: Option<String>,
    /// Expected substring of the verify command's stdout. Supports the
    /// `{{target}}` placeholder which expands to the migration target path,
    /// e.g. verifying maven's repository points at the new location.
    #[serde(default)]
    pub verify_expect_contains: Option<String>,
    /// Cleanup policies, executed in order.
    #[serde(default, alias = "cleanup")]
    pub cleanups: Vec<ToolCleanup>,
}

/// Root document of the tool spec JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpecs {
    pub version: u32,
    #[serde(default)]
    pub updated_at: i64,
    pub tools: Vec<ToolSpec>,
}

fn override_path() -> AppResult<PathBuf> {
    Ok(crate::infra::store::sqlite::app_data_dir()?.join("tool_specs.json"))
}

/// Load specs: user/server override in app data wins, built-in is the fallback.
///
/// Legacy override files carrying bare shell cleanup commands are migrated
/// in place when their command matches a whitelisted action exactly; files
/// with non-matching commands fall back to the built-in spec with a warning
/// (R2-07 legacy migration clause).
pub fn load() -> ToolSpecs {
    if let Ok(p) = override_path() {
        if let Ok(text) = std::fs::read_to_string(&p) {
            match serde_json::from_str::<ToolSpecs>(&text) {
                Ok(mut specs) => {
                    match migrate_legacy_shell(&mut specs) {
                        LegacyShellMigration::None => return specs,
                        LegacyShellMigration::Rewritten => {
                            if let Err(e) = save(&specs) {
                                tracing::warn!("legacy shell spec rewritten but save failed: {e}");
                            }
                            return specs;
                        }
                        LegacyShellMigration::Irreconcilable => {
                            tracing::warn!(
                                "tool_specs.json override contains non-whitelisted shell \
                                 commands; falling back to built-in spec"
                            );
                        }
                    }
                }
                Err(e) => tracing::warn!("tool_specs.json override invalid ({e}); using built-in"),
            }
        }
    }
    serde_json::from_str(BUILTIN).expect("built-in tool_specs.json must be valid")
}

/// Outcome of legacy-shell detection for an override spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LegacyShellMigration {
    /// No bare shell strings — nothing to do.
    None,
    /// Every legacy command matched a whitelisted action; rewritten in place.
    Rewritten,
    /// At least one command does not match any whitelisted action.
    Irreconcilable,
}

fn legacy_action_id(cmd: &str) -> Option<&'static str> {
    crate::domain::cleanup::actions::SHELL_ACTIONS
        .iter()
        .find(|a| format!("{} {}", a.exe, a.args.join(" ")) == cmd.trim())
        .map(|a| a.id)
}

fn migrate_legacy_shell(specs: &mut ToolSpecs) -> LegacyShellMigration {
    let mut touched = false;
    for tool in &mut specs.tools {
        for cleanup in &mut tool.cleanups {
            if cleanup.strategy == "shell" {
                let Some(cmd) = cleanup.shell.as_deref() else {
                    continue; // already action_id based
                };
                let Some(id) = legacy_action_id(cmd) else {
                    return LegacyShellMigration::Irreconcilable;
                };
                cleanup.action_id = Some(id.to_string());
                cleanup.shell = None;
                touched = true;
            }
        }
    }
    if touched {
        LegacyShellMigration::Rewritten
    } else {
        LegacyShellMigration::None
    }
}

/// Persist an override spec into the app data directory.
pub fn save(specs: &ToolSpecs) -> AppResult<()> {
    let p = override_path()?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(specs)?)?;
    Ok(())
}

/// Validate a spec document before accepting it from the UI or a server.
pub fn validate(specs: &ToolSpecs) -> AppResult<()> {
    const VALID: [&str; 15] = [
        "Docker", "Maven", "Gradle", "Node", "Npm", "Pnpm", "Python", "Cargo", "Wsl",
        "HuggingFace", "Go", "Playwright", "Uv", "Yarn", "Temp",
    ];
    for t in &specs.tools {
        if !VALID.contains(&t.tool.as_str()) {
            return Err(AppError::CheckFailed(format!("未知工具名: {}", t.tool)));
        }
        if !["windows", "macos", "linux"].contains(&t.os.as_str()) {
            return Err(AppError::CheckFailed(format!(
                "工具 {} 的 os 必须为 windows/macos/linux（当前: {}）",
                t.tool, t.os
            )));
        }
        validate_cleanup_rules(t)?;
    }
    Ok(())
}

/// Cleanup-safety validation rules (design 2.2.2, R2-05/R2-07):
/// 1. shell strategies must reference a whitelisted action_id; a bare shell
///    string is rejected outright (no external command injection, AC2-5).
/// 2. `risk` values must be safe | dependency | data.
/// 3. Data entries may not downgrade their risk below `data`.
/// 4. probe_id must reference the probe whitelist.
fn validate_cleanup_rules(t: &ToolSpec) -> AppResult<()> {
    for d in &t.dirs {
        if let Some(risk) = &d.risk {
            if !matches!(risk.as_str(), "safe" | "dependency" | "data") {
                return Err(AppError::CheckFailed(format!(
                    "工具 {} 目录 {} 的 risk 取值非法: {}",
                    t.tool, d.path, risk
                )));
            }
            if d.dir_type == "Data" && risk != "data" {
                return Err(AppError::CheckFailed(format!(
                    "工具 {} 的 Data 目录 {} 风险等级不可降级",
                    t.tool, d.path
                )));
            }
        }
        if let Some(pid) = &d.probe_id {
            if crate::domain::cleanup::actions::lookup_probe_action(pid).is_none() {
                return Err(AppError::CheckFailed(format!(
                    "工具 {} 目录 {} 的 probe_id 不在探测白名单中: {}",
                    t.tool, d.path, pid
                )));
            }
        }
    }
    for c in &t.cleanups {
        if let Some(risk) = &c.risk {
            if !matches!(risk.as_str(), "safe" | "dependency" | "data") {
                return Err(AppError::CheckFailed(format!(
                    "工具 {} 清理策略的 risk 取值非法: {}",
                    t.tool, risk
                )));
            }
        }
        if c.strategy == "shell" {
            if c.shell.is_some() {
                return Err(AppError::CheckFailed(
                    "不允许外部注入 shell 命令，请引用 action_id".into(),
                ));
            }
            let Some(action_id) = &c.action_id else {
                return Err(AppError::CheckFailed(
                    "shell 清理策略必须引用内置 action_id".into(),
                ));
            };
            if crate::domain::cleanup::actions::lookup_shell_action(action_id).is_none() {
                return Err(AppError::CheckFailed(format!(
                    "action_id 不在白名单中: {}",
                    action_id
                )));
            }
        }
    }
    Ok(())
}

/// The OS key this build targets ("windows" | "macos" | "linux").
pub fn current_os() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "windows"
    }
}

fn spec_for(tool: crate::domain::models::ToolType) -> Option<ToolSpec> {
    let name = format!("{:?}", tool);
    load()
        .tools
        .into_iter()
        .find(|t| t.tool == name && t.os == current_os())
}

/// Run every configured cleanup policy for a tool in order and aggregate the
/// results into a single report.
pub fn cleanup_tool(tool: crate::domain::models::ToolType) -> AppResult<CleanupReport> {
    let name = format!("{:?}", tool);
    let cleanups = load()
        .tools
        .into_iter()
        .find(|s| s.tool == name && s.os == current_os())
        .map(|s| s.cleanups)
        .unwrap_or_default();
    if cleanups.is_empty() {
        return Err(AppError::CheckFailed(format!("{} 未配置清理策略", name)));
    }
    let mut aggregated = CleanupReport {
        mode: String::new(),
        removed_files: 0,
        removed_bytes: 0,
        failed_files: 0,
        output: String::new(),
        external_interference: false,
        measured_before_bytes: None,
        measured_after_bytes: None,
    };
    for c in &cleanups {
        let report = run_policy(tool, c)?;
        if !aggregated.mode.is_empty() {
            aggregated.mode.push_str(" + ");
        }
        aggregated.mode.push_str(&report.mode);
        aggregated.removed_files += report.removed_files;
        aggregated.removed_bytes += report.removed_bytes;
        aggregated.failed_files += report.failed_files;
        aggregated.external_interference |= report.external_interference;
        aggregated.measured_before_bytes =
            add_opt(aggregated.measured_before_bytes, report.measured_before_bytes);
        aggregated.measured_after_bytes =
            add_opt(aggregated.measured_after_bytes, report.measured_after_bytes);
        if !report.output.is_empty() {
            if !aggregated.output.is_empty() {
                aggregated.output.push_str(" | ");
            }
            aggregated.output.push_str(&report.output);
        }
    }
    Ok(aggregated)
}

/// Sum two optional measurements; `None` means "not measurable" and is
/// neutral for aggregation.
fn add_opt(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x + y),
        (None, other) => other,
        (other, None) => other,
    }
}

/// Shell-cleanup byte diff (R2-02/Q7): the freed amount is
/// `before - after`. A negative difference (`after > before`) means another
/// process wrote into the directory during the cleanup — report zero freed
/// bytes and flag the interference instead of under/overflowing.
fn diff_removed(
    before: Option<u64>,
    after: Option<u64>,
) -> (u64, bool) {
    match (before, after) {
        (Some(b), Some(a)) if b >= a => (b - a, false),
        (Some(_), Some(_)) => (0, true),
        // No measurement source at all (docker prune, D2): zero bytes.
        _ => (0, false),
    }
}

/// Total bytes over a set of measurement directories (missing dirs count 0).
/// `None` means there is no measurement source at all (empty dir set).
fn measure_dirs_total(dirs: &[PathBuf]) -> Option<u64> {
    if dirs.is_empty() {
        return None;
    }
    let mut total = 0u64;
    for dir in dirs {
        // Synchronous walk: run_policy may be invoked from async contexts,
        // and dir_size_detail would need a runtime handle we may not have.
        total += dir_size_blocking(dir);
    }
    Some(total)
}

/// Synchronous full-tree byte count (measurement helper).
fn dir_size_blocking(dir: &PathBuf) -> u64 {
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

/// Execute one cleanup policy.
fn run_policy(
    tool: crate::domain::models::ToolType,
    cleanup: &ToolCleanup,
) -> AppResult<CleanupReport> {
    match cleanup.strategy.as_str() {
        "shell" => {
            // R2-07: dispatch through the built-in whitelist — the spec only
            // carries an action_id, never a command string.
            let action_id = cleanup.action_id.as_deref().ok_or_else(|| {
                AppError::CheckFailed("shell 清理策略缺少 action_id（禁止注入命令）".into())
            })?;
            let action = crate::domain::cleanup::actions::lookup_shell_action(action_id)
                .ok_or_else(|| {
                    AppError::CheckFailed(format!("action_id 不在白名单中: {}", action_id))
                })?;
            // Measurement directories (R2-02): spec dir overrides win, else
            // the action registry's measure source; empty set = unmeasurable.
            let measure_dirs: Vec<PathBuf> = match &cleanup.dirs {
                Some(list) => {
                    list.iter().map(|p| PathBuf::from(expand_vars(p))).collect()
                }
                None => match action.measure_source {
                    MeasureSource::ToolCache(t) => cache_dirs(t),
                    MeasureSource::None => Vec::new(),
                },
            };
            let measured_before = measure_dirs_total(&measure_dirs);
            let out = crate::infra::winapi::quiet::command(action.exe)
                .args(action.args)
                .output()
                .map_err(|e| AppError::IoError(format!("清理命令启动失败: {}", e)))?;
            let measured_after = measure_dirs_total(&measure_dirs);
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let mut output = if out.status.success() {
                stdout.trim().to_string()
            } else {
                format!("命令退出码非 0: {}", stdout.trim())
            };
            let (removed_bytes, external_interference) =
                diff_removed(measured_before, measured_after);
            if measured_before.is_none() {
                // D2 final: docker prune acts on Data dirs — bytes stay 0,
                // the report carries only the command output plus the note.
                output.push_str("（无法度量字节）");
            }
            Ok(CleanupReport {
                mode: format!("shell:{}", action_id),
                removed_files: 0,
                removed_bytes,
                failed_files: 0,
                output,
                external_interference,
                measured_before_bytes: measured_before,
                measured_after_bytes: measured_after,
            })
        }
        "delete_stale" => {
            let max_age = cleanup
                .max_age_days
                .ok_or_else(|| AppError::CheckFailed("delete_stale 策略缺少 max_age_days".into()))?;
            let dirs = match &cleanup.dirs {
                Some(list) => list
                    .iter()
                    .map(|p| PathBuf::from(expand_vars(p)))
                    .collect::<Vec<_>>(),
                None => cache_dirs(tool),
            };
            if dirs.is_empty() {
                return Err(AppError::CheckFailed(format!("{} 未配置缓存目录", tool_display(tool))));
            }
            let mut removed_files = 0u64;
            let mut removed_bytes = 0u64;
            let mut failed_files = 0u64;
            for dir in &dirs {
                let outcome = delete_stale_in(dir, max_age);
                removed_files += outcome.removed_files;
                removed_bytes += outcome.removed_bytes;
                failed_files += outcome.failed_files;
            }
            Ok(CleanupReport {
                mode: format!("delete_stale (>{}d)", max_age),
                removed_files,
                removed_bytes,
                failed_files,
                output: String::new(),
                external_interference: false,
                measured_before_bytes: None,
                measured_after_bytes: None,
            })
        }
        other => Err(AppError::CheckFailed(format!("未知清理策略: {}", other))),
    }
}

fn tool_display(tool: crate::domain::models::ToolType) -> String {
    format!("{:?}", tool)
}

/// The shell command used to verify a tool still works after migration.
pub fn verify_command(tool: crate::domain::models::ToolType) -> Option<String> {
    spec_for(tool).and_then(|s| s.verify_shell)
}

/// The expected verify-output substring with `{{target}}` expanded, if the
/// spec defines one for this tool.
pub fn verify_expectation(tool: crate::domain::models::ToolType, target: &str) -> Option<String> {
    spec_for(tool)
        .and_then(|s| s.verify_expect_contains)
        .map(|tpl| tpl.replace("{{target}}", target))
}

/// Run a shell command, returning (exit_ok, stdout) when the process spawned.
pub fn run_shell_capture(cmd: &str) -> Option<(bool, String)> {
    let out = crate::infra::winapi::quiet::command("cmd")
        .args(["/C", cmd])
        .output()
        .ok()?;
    Some((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    ))
}

/// The display command of the first shell-based cleanup action configured
/// for a tool (resolved from the whitelist — not a spec-injected string).
pub fn cleanup_command(tool: crate::domain::models::ToolType) -> Option<String> {
    spec_for(tool).and_then(|s| {
        s.cleanups
            .iter()
            .find(|c| c.strategy == "shell")
            .and_then(|c| c.action_id.as_deref())
            .and_then(crate::domain::cleanup::actions::lookup_shell_action)
            .map(|a| format!("{} {}", a.exe, a.args.join(" ")))
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_accepts_builtin_spec() {
        let specs: ToolSpecs = serde_json::from_str(BUILTIN).expect("builtin must parse");
        // Built-in v3 carries per-platform entries (windows/macos/linux).
        assert_eq!(specs.tools.len(), 41);
        assert!(validate(&specs).is_ok());
    }

    #[test]
    fn validate_rejects_unknown_tool() {
        let specs = ToolSpecs {
            version: 1,
            updated_at: 0,
            tools: vec![ToolSpec {
                tool: "FooBar".into(),
                os: "windows".into(),
                display_name: "Fake".into(),
                executable: None,
                supports_official_config: false,
                dirs: vec![],
                env_setup_shell: None,
                verify_shell: None,
                verify_expect_contains: None,
                cleanups: vec![],
            }],
        };
        let err = validate(&specs).expect_err("unknown tool must be rejected");
        assert!(err.to_string().contains("未知工具名"));
    }

    #[test]
    fn validate_rejects_unknown_os() {
        let specs = ToolSpecs {
            version: 1,
            updated_at: 0,
            tools: vec![ToolSpec {
                tool: "Maven".into(),
                os: "solaris".into(),
                display_name: "Maven".into(),
                executable: None,
                supports_official_config: false,
                dirs: vec![],
                env_setup_shell: None,
                verify_shell: None,
                verify_expect_contains: None,
                cleanups: vec![],
            }],
        };
        let err = validate(&specs).expect_err("unknown os must be rejected");
        assert!(err.to_string().contains("os"));
    }

    fn cleanup(strategy: &str, shell: Option<&str>, action_id: Option<&str>) -> ToolCleanup {
        ToolCleanup {
            strategy: strategy.into(),
            max_age_days: None,
            shell: shell.map(|s| s.into()),
            action_id: action_id.map(|s| s.into()),
            risk: None,
            dirs: None,
        }
    }

    fn dir(dir_type: &str, path: &str, risk: Option<&str>, probe_id: Option<&str>) -> ToolDirSpec {
        ToolDirSpec {
            dir_type: dir_type.into(),
            path: path.into(),
            env_override: None,
            config_key: None,
            risk: risk.map(|s| s.into()),
            probe_id: probe_id.map(|s| s.into()),
        }
    }

    fn spec_with(dirs: Vec<ToolDirSpec>, cleanups: Vec<ToolCleanup>) -> ToolSpecs {
        ToolSpecs {
            version: 1,
            updated_at: 0,
            tools: vec![ToolSpec {
                tool: "Maven".into(),
                os: "windows".into(),
                display_name: "Maven".into(),
                executable: None,
                supports_official_config: false,
                dirs,
                env_setup_shell: None,
                verify_shell: None,
                verify_expect_contains: None,
                cleanups,
            }],
        }
    }

    // ── cleanup validation rules (R2-05/R2-07) ───────────────────────────

    #[test]
    fn validate_rejects_bare_shell_string() {
        // AC2-5: a bare command string must be refused, never executed.
        let specs = spec_with(vec![], vec![cleanup("shell", Some("npm cache clean --force"), None)]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("不允许外部注入 shell 命令"), "{err}");
        // Even alongside a valid action_id the bare string is refused.
        let specs =
            spec_with(vec![], vec![cleanup("shell", Some("echo hi"), Some("npm_cache_clean"))]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("不允许外部注入 shell 命令"), "{err}");
    }

    #[test]
    fn validate_rejects_unknown_action_id() {
        let specs = spec_with(vec![], vec![cleanup("shell", None, Some("rm_rf_everything"))]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("白名单"), "{err}");
    }

    #[test]
    fn validate_accepts_whitelisted_shell_action() {
        let specs = spec_with(vec![], vec![cleanup("shell", None, Some("npm_cache_clean"))]);
        assert!(validate(&specs).is_ok());
    }

    #[test]
    fn validate_rejects_bad_risk_value() {
        let specs = spec_with(vec![dir("Cache", "C:\\c", Some("suspicious"), None)], vec![]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("risk 取值非法"), "{err}");
    }

    #[test]
    fn validate_rejects_data_risk_downgrade() {
        let specs = spec_with(vec![dir("Data", "C:\\d", Some("safe"), None)], vec![]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("不可降级"), "{err}");
        // Dependency may upgrade to data (stricter is allowed).
        let ok = spec_with(vec![dir("Dependency", "C:\\m2", Some("data"), None)], vec![]);
        assert!(validate(&ok).is_ok());
    }

    #[test]
    fn validate_rejects_unknown_probe_id() {
        let specs = spec_with(vec![dir("Cache", "C:\\c", None, Some("not_whitelisted"))], vec![]);
        let err = validate(&specs).unwrap_err();
        assert!(err.to_string().contains("探测白名单"), "{err}");
        let ok = spec_with(vec![dir("Cache", "C:\\c", None, Some("pnpm_store_path"))], vec![]);
        assert!(validate(&ok).is_ok());
    }

    // ── shell diff measurement (R2-02/Q7) ────────────────────────────────

    #[test]
    fn diff_removed_positive_delta() {
        assert_eq!(diff_removed(Some(500), Some(200)), (300, false));
    }

    #[test]
    fn diff_removed_zero_delta() {
        assert_eq!(diff_removed(Some(500), Some(500)), (0, false));
    }

    #[test]
    fn diff_removed_negative_delta_flags_interference() {
        // Q7 final: a negative diff is external interference — 0 bytes and
        // the flag, never an underflow.
        assert_eq!(diff_removed(Some(200), Some(500)), (0, true));
    }

    #[test]
    fn diff_removed_without_measurements_is_zero() {
        assert_eq!(diff_removed(None, None), (0, false));
        assert_eq!(diff_removed(Some(100), None), (0, false));
        assert_eq!(diff_removed(None, Some(100)), (0, false));
    }

    #[test]
    fn measure_dirs_total_empty_set_is_unmeasurable() {
        assert_eq!(measure_dirs_total(&[]), None, "no dirs = no source (docker, D2)");
    }

    #[test]
    fn measure_dirs_total_sums_existing_and_missing() {
        let dir = std::env::temp_dir().join("devspace_measure_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), vec![b'x'; 100]).unwrap();
        let missing = std::env::temp_dir().join("devspace_measure_missing_dir");
        let _ = std::fs::remove_dir_all(&missing);
        assert_eq!(measure_dirs_total(&[dir.clone(), missing]), Some(100));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── legacy shell migration (R2-07 存量迁移条款) ──────────────────────

    #[test]
    fn legacy_matching_shell_command_is_rewritten() {
        let mut specs = spec_with(
            vec![],
            vec![cleanup("shell", Some("npm cache clean --force"), None)],
        );
        assert_eq!(migrate_legacy_shell(&mut specs), LegacyShellMigration::Rewritten);
        let c = &specs.tools[0].cleanups[0];
        assert_eq!(c.action_id.as_deref(), Some("npm_cache_clean"));
        assert!(c.shell.is_none(), "the bare command must be cleared");
    }

    #[test]
    fn legacy_non_matching_shell_command_is_irreconcilable() {
        let mut specs =
            spec_with(vec![], vec![cleanup("shell", Some("del /S /Q C:\\everything"), None)]);
        assert_eq!(migrate_legacy_shell(&mut specs), LegacyShellMigration::Irreconcilable);
    }

    #[test]
    fn legacy_action_id_matches_registry_display_strings() {
        // The registry display strings must match what the built-in spec
        // used to carry, or the migration would be dead code.
        assert_eq!(
            legacy_action_id("npm cache clean --force"),
            Some("npm_cache_clean")
        );
        assert_eq!(legacy_action_id("  pnpm store prune  "), Some("pnpm_store_prune"), "trim is tolerated");
        assert_eq!(legacy_action_id("npm cache clean"), None, "partial match must not resolve");
    }
}