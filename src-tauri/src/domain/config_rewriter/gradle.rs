use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::AppResult;

/// Gradle properties: `%USERPROFILE%\.gradle\gradle.properties`
fn gradle_properties() -> PathBuf {
    let home = crate::domain::config_rewriter::home_dir().to_string_lossy().to_string();
    PathBuf::from(home).join(".gradle").join("gradle.properties")
}

/// Rewrite `gradle.user.home` to point at `target`.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = gradle_properties();
    let bak = backup(&cfg)?;
    let target_str = target.to_string_lossy().to_string();
    let mut lines: Vec<String> = if cfg.exists() {
        std::fs::read_to_string(&cfg)?
            .lines()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    let key = "gradle.user.home";
    if let Some(line) = lines.iter_mut().find(|l| l.trim_start().starts_with(key)) {
        *line = format!("{}={}", key, target_str);
    } else {
        lines.push(format!("{}={}", key, target_str));
    }
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, lines.join("\n") + "\n")?;
    Ok(bak.into_iter().collect())
}