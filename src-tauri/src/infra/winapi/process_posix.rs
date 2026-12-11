use std::path::Path;

use crate::error::{AppError, AppResult};

/// A process holding a lock on a scanned directory.
#[derive(Debug, Clone)]
pub struct OccupyingProcess {
    pub pid: u32,
    pub name: String,
    pub executable: String,
}

/// POSIX holder detection is not implemented in v1 (lsof integration
/// pending); returns an empty list so the occupancy pre-check passes
/// conservatively.
pub fn list_holders(_path: &Path) -> AppResult<Vec<OccupyingProcess>> {
    Ok(Vec::new())
}

/// Terminate a process by PID via the `kill` command.
pub fn kill_process(pid: u32) -> AppResult<()> {
    let out = crate::infra::winapi::quiet::command("kill")
        .arg(pid.to_string())
        .output()
        .map_err(|e| AppError::IoError(format!("kill failed: {}", e)))?;
    if !out.status.success() {
        return Err(AppError::PermissionDenied(format!(
            "kill pid {} failed",
            pid
        )));
    }
    Ok(())
}