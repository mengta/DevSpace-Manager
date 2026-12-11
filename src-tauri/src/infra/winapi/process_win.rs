use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, ERROR_SUCCESS};
use windows::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, RM_PROCESS_INFO,
};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

use crate::error::{AppError, AppResult};

/// A process holding a lock on a scanned directory.
#[derive(Debug, Clone)]
pub struct OccupyingProcess {
    pub pid: u32,
    pub name: String,
    pub executable: String,
}

/// Enumerate processes currently holding `path` open via the Restart Manager.
///
/// Returns an empty vector when nothing holds the path.
pub fn list_holders(path: &Path) -> AppResult<Vec<OccupyingProcess>> {
    let mut session_handle: u32 = 0;
    let mut session_key = [0u16; 256];
    let start = unsafe { RmStartSession(&mut session_handle, 0, PWSTR(session_key.as_mut_ptr())) };
    if start != ERROR_SUCCESS {
        return Err(AppError::IoError(format!(
            "RmStartSession failed: {:?}",
            start
        )));
    }

    let path_w: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let files = [windows::core::PCWSTR(path_w.as_ptr())];
    let rg = unsafe { RmRegisterResources(session_handle, Some(&files), None, None) };
    if rg != ERROR_SUCCESS {
        let _ = unsafe { RmEndSession(session_handle) };
        return Err(AppError::IoError(format!(
            "RmRegisterResources failed: {:?}",
            rg
        )));
    }

    let mut proc_infos = vec![RM_PROCESS_INFO::default(); 64];
    let mut needed: u32 = proc_infos.len() as u32;
    let mut count: u32 = proc_infos.len() as u32;
    let mut reboot_reasons: u32 = 0;
    let get = unsafe {
        RmGetList(
            session_handle,
            &mut needed,
            &mut count,
            Some(proc_infos.as_mut_ptr()),
            &mut reboot_reasons,
        )
    };
    let _ = unsafe { RmEndSession(session_handle) };
    if get != ERROR_SUCCESS {
        return Ok(Vec::new());
    }

    let mut result = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let info = &proc_infos[i];
        let pid = info.Process.dwProcessId;
        let name = from_wide(&info.strAppName);
        result.push(OccupyingProcess {
            pid,
            name,
            executable: String::new(),
        });
    }
    Ok(result)
}

/// Terminate a process by PID. Requires `PROCESS_TERMINATE` access (granted for
/// processes owned by the current user or when elevated).
pub fn kill_process(pid: u32) -> AppResult<()> {
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, BOOL(0), pid) }
        .map_err(|_| AppError::PermissionDenied(format!("OpenProcess failed for pid {}", pid)))?;
    let ok = unsafe { TerminateProcess(handle, 1) };
    let _ = unsafe { CloseHandle(handle) };
    if ok.is_err() {
        return Err(AppError::IoError(format!(
            "TerminateProcess failed for pid {}: {:?}",
            pid, ok
        )));
    }
    Ok(())
}

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_holders_for_temp_dir_does_not_panic() {
        let dir = std::env::temp_dir();
        let _ = list_holders(&dir);
    }
}