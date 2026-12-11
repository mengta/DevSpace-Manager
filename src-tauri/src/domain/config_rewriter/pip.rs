use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::AppResult;

/// pip config location is platform-specific: `%APPDATA%\pip\pip.ini` on
/// Windows, `~/.config/pip/pip.conf` on Unix.
fn pip_conf() -> PathBuf {
    #[cfg(windows)]
    let path = {
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        PathBuf::from(appdata).join("pip").join("pip.ini")
    };
    #[cfg(not(windows))]
    let path = crate::domain::config_rewriter::home_dir()
        .join(".config")
        .join("pip")
        .join("pip.conf");
    path
}

/// Rewrite `[global] cache-dir` to point under `target`.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = pip_conf();
    let bak = backup(&cfg)?;
    let cache = target.join("pip").join("Cache").to_string_lossy().to_string();

    let mut text = if cfg.exists() {
        std::fs::read_to_string(&cfg)?
    } else {
        "[global]\n".to_string()
    };
    if !text.contains("[global]") {
        text.push_str("[global]\n");
    }
    let lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut replaced = false;
    let mut in_global = false;
    for line in &lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_global = trimmed == "[global]";
            out.push(line.clone());
            continue;
        }
        if in_global && trimmed.starts_with("cache-dir") {
            out.push(format!("cache-dir = {}", cache));
            replaced = true;
            continue;
        }
        out.push(line.clone());
    }
    if !replaced {
        out.push(format!("cache-dir = {}", cache));
    }
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, out.join("\n") + "\n")?;
    Ok(bak.into_iter().collect())
}