use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
}

/// Cleanup policy for a tool's caches (server-tunable). A tool may declare
/// several policies; they run in order and their results are aggregated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCleanup {
    /// "delete_stale" | "shell".
    pub strategy: String,
    #[serde(default)]
    pub max_age_days: Option<u32>,
    /// Shell command executed when strategy == "shell".
    #[serde(default)]
    pub shell: Option<String>,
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
pub fn load() -> ToolSpecs {
    if let Ok(p) = override_path() {
        if let Ok(text) = std::fs::read_to_string(&p) {
            match serde_json::from_str::<ToolSpecs>(&text) {
                Ok(specs) => return specs,
                Err(e) => tracing::warn!("tool_specs.json override invalid ({e}); using built-in"),
            }
        }
    }
    serde_json::from_str(BUILTIN).expect("built-in tool_specs.json must be valid")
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
        output: String::new(),
    };
    for c in &cleanups {
        let report = run_policy(tool, c)?;
        if !aggregated.mode.is_empty() {
            aggregated.mode.push_str(" + ");
        }
        aggregated.mode.push_str(&report.mode);
        aggregated.removed_files += report.removed_files;
        aggregated.removed_bytes += report.removed_bytes;
        if !report.output.is_empty() {
            if !aggregated.output.is_empty() {
                aggregated.output.push_str(" | ");
            }
            aggregated.output.push_str(&report.output);
        }
    }
    Ok(aggregated)
}

/// Execute one cleanup policy.
fn run_policy(
    tool: crate::domain::models::ToolType,
    cleanup: &ToolCleanup,
) -> AppResult<CleanupReport> {
    match cleanup.strategy.as_str() {
        "shell" => {
            let cmd = cleanup
                .shell
                .as_deref()
                .ok_or_else(|| AppError::CheckFailed("shell 清理策略缺少命令".into()))?;
            #[cfg(windows)]
            let out = crate::infra::winapi::quiet::command("cmd")
                .args(["/C", cmd])
                .output()
                .map_err(|e| AppError::IoError(format!("清理命令启动失败: {}", e)))?;
            #[cfg(not(windows))]
            let out = crate::infra::winapi::quiet::command("sh")
                .args(["-c", cmd])
                .output()
                .map_err(|e| AppError::IoError(format!("清理命令启动失败: {}", e)))?;
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let output = if out.status.success() {
                stdout.trim().to_string()
            } else {
                format!("命令退出码非 0: {}", stdout.trim())
            };
            Ok(CleanupReport {
                mode: format!("shell: {}", cmd),
                removed_files: 0,
                removed_bytes: 0,
                output,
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
            for dir in &dirs {
                let (f, b) = delete_stale_in(dir, max_age);
                removed_files += f;
                removed_bytes += b;
            }
            Ok(CleanupReport {
                mode: format!("delete_stale (>{}d)", max_age),
                removed_files,
                removed_bytes,
                output: String::new(),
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

/// The first shell-based cleanup command configured for a tool.
pub fn cleanup_command(tool: crate::domain::models::ToolType) -> Option<String> {
    spec_for(tool).and_then(|s| {
        s.cleanups
            .iter()
            .find(|c| c.strategy == "shell")
            .and_then(|c| c.shell.clone())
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
}