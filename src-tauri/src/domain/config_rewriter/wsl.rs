use std::path::Path;

use crate::domain::config_rewriter::ConfigFileBackup;
use crate::error::{AppError, AppResult};

/// WSL data relocation uses `wsl --export <distro> <tar>` then
/// `wsl --unregister <distro>` then `wsl --import <distro> <target> <tar>`.
///
/// This is a destructive, distro-aware operation; the snapshot must be taken
/// before calling. Here we only locate the default distro and record the
/// intended target — the actual export/import is orchestrated by the migration
/// Saga (services::migrate) because it needs progress + cancel wiring.
pub fn rewrite(source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let distros = list_distros()?;
    if distros.is_empty() {
        return Err(AppError::FsUnsupported("未找到已安装的 WSL 发行版".into()));
    }
    // Record intent in a sidecar file next to the target so the Saga can pick
    // it up. The real export/import happens in the service layer.
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let manifest = target.join(".devspace-wsl-intent.json");
    let payload = serde_json::json!({
        "distros": distros,
        "source": source.to_string_lossy(),
        "target": target.to_string_lossy(),
    });
    std::fs::write(&manifest, serde_json::to_string_pretty(&payload)?)?;
    Ok(Vec::new())
}

/// List installed WSL distros by parsing `wsl -l -q`.
fn list_distros() -> AppResult<Vec<String>> {
    let output = crate::infra::winapi::quiet::command("wsl")
        .args(["-l", "-q"])
        .output()
        .map_err(|e| AppError::ToolUnhealthy(format!("wsl -l -q 失败: {}", e)))?;
    if !output.status.success() {
        return Ok(Vec::new());
    }
    // WSL prints UTF-16LE on Windows.
    let text = String::from_utf16_lossy(
        &output
            .stdout
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect::<Vec<u16>>(),
    );
    Ok(text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_distros_does_not_panic() {
        let _ = list_distros();
    }
}