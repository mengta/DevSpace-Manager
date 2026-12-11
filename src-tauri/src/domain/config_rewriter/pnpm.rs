use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::AppResult;

/// pnpm config: `%USERPROFILE%\.npmrc` (pnpm reads the same .npmrc) plus
/// `store-dir` set via `pnpm config set`. We write `store-dir` into the user
/// `.npmrc`.
fn npmrc() -> PathBuf {
    let home = crate::domain::config_rewriter::home_dir().to_string_lossy().to_string();
    PathBuf::from(home).join(".npmrc")
}

/// Rewrite pnpm `store-dir` to point under `target`.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = npmrc();
    let bak = backup(&cfg)?;
    let store = format!("{}\\pnpm\\store", target.to_string_lossy());
    let mut lines: Vec<String> = if cfg.exists() {
        std::fs::read_to_string(&cfg)?
            .lines()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    if let Some(line) = lines.iter_mut().find(|l| l.trim_start().starts_with("store-dir")) {
        *line = format!("store-dir={}", store);
    } else {
        lines.push(format!("store-dir={}", store));
    }
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, lines.join("\n") + "\n")?;
    Ok(bak.into_iter().collect())
}