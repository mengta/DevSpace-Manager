use std::path::PathBuf;

use crate::domain::models::DiskStrategy;
use crate::error::{AppError, AppResult};

/// `%APPDATA%\devspace-manager\settings.json`
pub fn settings_path() -> AppResult<PathBuf> {
    Ok(crate::infra::store::sqlite::app_data_dir()?.join("settings.json"))
}

/// Load settings. Returns `DiskStrategy::default()` when the file is missing or
/// cannot be parsed (never blocks the app from starting).
pub async fn load() -> AppResult<DiskStrategy> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(DiskStrategy::default());
    }
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(t) => t,
        Err(_) => return Ok(DiskStrategy::default()),
    };
    let strategy: DiskStrategy = serde_json::from_str(&text)
        .unwrap_or_else(|_| DiskStrategy::default());
    Ok(strategy)
}

/// Persist settings atomically (temp file + rename).
pub async fn save(strategy: &DiskStrategy) -> AppResult<()> {
    let path = settings_path()?;
    crate::infra::fs::atomic::write_atomic_json(&path, strategy).await?;
    Ok(())
}

/// Synchronous load for use on blocking threads.
pub fn load_sync() -> AppResult<DiskStrategy> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(DiskStrategy::default());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| AppError::IoError(e.to_string()))?;
    Ok(serde_json::from_str(&text).unwrap_or_else(|_| DiskStrategy::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_roundtrip() {
        let mut s = DiskStrategy::default();
        s.alert_threshold_percent = 20;
        save(&s).await.unwrap();
        let loaded = load().await.unwrap();
        assert_eq!(loaded.alert_threshold_percent, 20);
        // restore default to keep test idempotent
        save(&DiskStrategy::default()).await.unwrap();
    }
}