use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::domain::models::TaskProgress;
use crate::error::AppResult;

/// Event channel names.
pub const TASK_PROGRESS: &str = "task://progress";
pub const TASK_COMPLETED: &str = "task://completed";
pub const RULE_TRIGGERED: &str = "rule://triggered";
pub const ALERT_DISK_THRESHOLD: &str = "alert://disk-threshold";
pub const ALERT_RULE_PAUSED: &str = "alert://rule-paused";

/// Thread-safe event emitter handed to service-layer async tasks.
#[derive(Clone)]
pub struct EventEmitter {
    handle: AppHandle,
}

impl EventEmitter {
    pub fn new(handle: AppHandle) -> Self {
        Self { handle }
    }

    pub fn task_progress(&self, payload: &TaskProgress) -> AppResult<()> {
        self.handle
            .emit(TASK_PROGRESS, payload)
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        Ok(())
    }

    pub fn task_completed(
        &self,
        task_id: &str,
        status: &str,
        message: Option<&str>,
    ) -> AppResult<()> {
        self.handle
            .emit(
                TASK_COMPLETED,
                serde_json::json!({
                    "task_id": task_id,
                    "status": status,
                    "message": message,
                }),
            )
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        Ok(())
    }


    pub fn rule_triggered(&self, rule_id: &str, result: &str) -> AppResult<()> {
        self.handle
            .emit(
                RULE_TRIGGERED,
                serde_json::json!({ "rule_id": rule_id, "result": result }),
            )
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        Ok(())
    }

    pub fn alert_disk_threshold(&self, drive: &str, free_percent: u8) -> AppResult<()> {
        self.handle
            .emit(
                ALERT_DISK_THRESHOLD,
                serde_json::json!({ "drive": drive, "free_percent": free_percent }),
            )
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        Ok(())
    }

    pub fn alert_rule_paused(&self, rule_id: &str, reason: &str) -> AppResult<()> {
        self.handle
            .emit(
                ALERT_RULE_PAUSED,
                serde_json::json!({ "rule_id": rule_id, "reason": reason }),
            )
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;
        Ok(())
    }
}

/// A shared, mutex-guarded emitter for use across async tasks.
pub type SharedEmitter = Arc<Mutex<EventEmitter>>;

pub fn shared(handle: AppHandle) -> SharedEmitter {
    Arc::new(Mutex::new(EventEmitter::new(handle)))
}