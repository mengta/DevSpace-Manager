use std::path::PathBuf;

use crate::domain::models::{DevEnvironment, DirType, ManagedDirectory, ToolType};
use crate::domain::scanner::tool_table::{expand_path, tool_table, ToolCapability};
use crate::error::AppResult;

/// Detect installed tools and their managed directories using the capability
/// table + environment variables. Only reads; never writes.
///
/// `size_timeout_secs` bounds per-directory size statistics.
pub async fn scan_default(size_timeout_secs: u64) -> AppResult<Vec<DevEnvironment>> {
    let mut envs = Vec::new();
    for cap in tool_table() {
        let env = build_environment(&cap, size_timeout_secs).await;
        envs.push(env);
    }
    Ok(envs)
}

/// Re-scan ONE tool (post-delete / post-migrate state refresh). Same rules
/// as `scan_default` but bounded to a single component, so the UI can refresh
/// a just-changed tool in milliseconds instead of rescanning everything.
pub async fn scan_tool(tool: ToolType, size_timeout_secs: u64) -> AppResult<DevEnvironment> {
    let cap = tool_table()
        .into_iter()
        .find(|c| c.tool == tool)
        .ok_or_else(|| {
            crate::error::AppError::CheckFailed(format!("{:?} 不在组件能力表中", tool))
        })?;
    Ok(build_environment(&cap, size_timeout_secs).await)
}

async fn build_environment(cap: &ToolCapability, size_timeout_secs: u64) -> DevEnvironment {
    let (installed, version, executable_path) = detect_installation(cap);
    let mut directories = Vec::new();
    for spec in &cap.directories {
        let Some((path, resolve_source)) = resolve_dir(spec) else { continue };
        let exists = path.exists();
        let outcome = if exists {
            Some(
                crate::infra::fs::size::dir_size_detail(&path, size_timeout_secs)
                    .await
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        let path_str = path.to_string_lossy().to_string();
        directories.push(ManagedDirectory {
            id: format!("{:?}-{}", cap.tool, spec.dir_type as u8),
            tool: cap.tool,
            dir_type: spec.dir_type,
            path: path_str.clone(),
            size_bytes: outcome.as_ref().map(|o| o.size_bytes).unwrap_or(0),
            installed: exists,
            migratable: exists,
            not_migratable_reason: if exists {
                None
            } else {
                Some("目录未生成".into())
            },
            migrated_to: None,
            config_key: spec.config_key.clone(),
            drive_letter: crate::domain::models::drive_letter_of(&path_str),
            scan_status: outcome
                .as_ref()
                .map(|o| o.status)
                .unwrap_or(crate::domain::models::ScanStatus::Completed),
            resolve_source,
        });
    }
    DevEnvironment {
        tool: cap.tool,
        display_name: cap.display_name.clone(),
        installed,
        version,
        executable_path,
        directories,
        health: crate::domain::models::HealthState::Unknown,
        supports_official_config: cap.supports_official_config,
    }
}

/// Resolve a spec dir through the three-tier resolver (T3-02): the resolved
/// path plus the source used (R3-12 groundwork).
fn resolve_dir(spec: &crate::domain::scanner::tool_table::DirSpec)
-> Option<(PathBuf, crate::domain::models::ResolveSource)> {
    let input = crate::domain::scanner::resolver::TieredInput {
        path: &spec.default_path,
        env_override: spec.env_override.as_deref(),
        probe_id: spec.probe_id.as_deref(),
    };
    let r = crate::domain::scanner::resolver::resolve_input(input);
    if r.path.as_os_str().is_empty() {
        return None;
    }
    Some((r.path, r.source))
}

/// Detect whether a tool is installed by looking for its executable on PATH
/// and its install env hint. Returns (installed, version, exe_path).
fn detect_installation(
    cap: &ToolCapability,
) -> (bool, Option<String>, Option<String>) {
    let exe = cap.executable.as_deref().unwrap_or("");
    if exe.is_empty() {
        return (false, None, None);
    }
    let which = which(exe);
    let installed = which.is_some();
    let version = if installed {
        detect_version(exe)
    } else {
        None
    };
    (installed, version, which)
}

fn which(exe: &str) -> Option<String> {
    let path_var = std::env::var("PATH").ok()?;
    let sep = if cfg!(windows) { ';' } else { ':' };
    let candidates: Vec<String> = if exe.ends_with(".exe") {
        vec![exe.to_string()]
    } else if cfg!(windows) {
        vec![format!("{}.exe", exe), exe.to_string()]
    } else {
        vec![exe.to_string()]
    };
    for dir in path_var.split(sep) {
        if dir.is_empty() {
            continue;
        }
        for cand in &candidates {
            let full = PathBuf::from(dir).join(cand);
            if full.is_file() {
                return Some(full.to_string_lossy().to_string());
            }
        }
    }
    None
}

fn detect_version(exe: &str) -> Option<String> {
    let arg = match exe {
        "cargo" | "node" | "npm" | "pnpm" | "python" | "gradle" => "--version",
        "docker" => "version",
        "mvn" => "-v",
        "wsl" => "--version",
        _ => "--version",
    };
    let output = crate::infra::winapi::quiet::command(exe).arg(arg).output();
    if let Ok(out) = output {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return Some(text.lines().next().unwrap_or("").trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn scan_default_returns_per_os_envs() {
        let envs = scan_default(5).await.unwrap();
        // Every tool with an entry for the current OS yields an environment
        // entry; uninstalled ones simply have no version/paths.
        let expected = crate::domain::scanner::specs::load()
            .tools
            .iter()
            .filter(|t| t.os == crate::domain::scanner::specs::current_os())
            .count();
        assert_eq!(envs.len(), expected);
    }

    #[test]
    fn which_finds_cmd() {
        // Platform-appropriate always-present command.
        let cmd = if cfg!(windows) { "cmd" } else { "sh" };
        let found = which(cmd);
        assert!(found.is_some());
    }
}