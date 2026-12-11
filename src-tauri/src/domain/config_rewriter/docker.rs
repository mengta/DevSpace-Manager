use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::{AppError, AppResult};

/// Docker `daemon.json` location: `%USERPROFILE%\.docker\daemon.json`
fn daemon_json() -> PathBuf {
    let home = crate::domain::config_rewriter::home_dir().to_string_lossy().to_string();
    PathBuf::from(home).join(".docker").join("daemon.json")
}

/// Rewrite `data-root` to point at `target`.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = daemon_json();
    let bak = backup(&cfg)?;
    let mut json: serde_json::Value = if cfg.exists() {
        serde_json::from_str(&std::fs::read_to_string(&cfg)?)?
    } else {
        serde_json::json!({})
    };
    let obj = json.as_object_mut().ok_or_else(|| {
        AppError::FsUnsupported("daemon.json 顶层不是对象".into())
    })?;
    obj.insert(
        "data-root".into(),
        serde_json::Value::String(target.to_string_lossy().to_string()),
    );
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, serde_json::to_string_pretty(&json)?)?;
    Ok(bak.into_iter().collect())
}