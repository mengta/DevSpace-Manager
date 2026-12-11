use std::path::Path;

use crate::error::{AppError, AppResult};

/// A process holding a lock on a scanned directory.
#[derive(Debug, Clone)]
pub struct OccupyingProcess {
    pub pid: u32,
    pub name: String,
    pub executable: String,
}

/// Enumerate processes currently holding `path` open. Bounded to ~5s by the
/// underlying Restart Manager call.
pub fn list_holders(path: &Path) -> AppResult<Vec<OccupyingProcess>> {
    let holders = crate::infra::winapi::process::list_holders(path)?;
    Ok(holders
        .into_iter()
        .map(|p| OccupyingProcess {
            pid: p.pid,
            name: p.name,
            executable: p.executable,
        })
        .collect())
}

/// Terminate a process by PID. Requires admin or ownership of the process.
pub fn kill(pid: u32) -> AppResult<()> {
    crate::infra::winapi::process::kill_process(pid)
}

/// Terminate every holder of `path`. Returns the PIDs that were killed.
pub fn kill_all_holders(path: &Path) -> AppResult<Vec<u32>> {
    let holders = list_holders(path)?;
    let mut killed = Vec::with_capacity(holders.len());
    for p in holders {
        match kill(p.pid) {
            Ok(_) => killed.push(p.pid),
            Err(AppError::PermissionDenied(_)) => return Err(AppError::PermissionDenied(format!(
                "无法终止进程 {} (pid={})，需要管理员权限",
                p.name, p.pid
            ))),
            Err(e) => return Err(e),
        }
    }
    Ok(killed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_holders_temp_dir_no_panic() {
        let _ = list_holders(&std::env::temp_dir());
    }
}