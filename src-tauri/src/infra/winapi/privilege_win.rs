use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::domain::models::AdminStatus;
use crate::error::{AppError, AppResult};

/// Detect whether the current process is elevated and whether symlinks can be
/// created without elevation (Windows developer mode or admin).
pub fn check_admin() -> AdminStatus {
    let is_admin = is_elevated();
    let can_symlink = is_admin || is_developer_mode_enabled();
    AdminStatus { is_admin, can_symlink }
}

/// Elevation check: open the service control manager with all access. Success
/// implies admin rights; failure falls back to `false`.
fn is_elevated() -> bool {
    use windows::Win32::System::Services::{OpenSCManagerW, SC_MANAGER_ALL_ACCESS};
    let result = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ALL_ACCESS) };
    match result {
        Ok(handle) => {
            let _ = handle; // handle closes on drop
            true
        }
        Err(_) => false,
    }
}

/// Developer mode is detected via the registry key
/// `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock` value
/// `AllowDevelopmentWithoutDevLicense` == 1.
fn is_developer_mode_enabled() -> bool {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        REG_VALUE_TYPE,
    };
    let sub: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value: Vec<u16> = "AllowDevelopmentWithoutDevLicense"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut key = HKEY::default();
        let opened = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        );
        if opened.is_err() {
            return false;
        }
        let mut buf = [0u8; 4];
        let mut len = 4u32;
        let mut kind = REG_VALUE_TYPE::default();
        let res = RegQueryValueExW(
            key,
            PCWSTR(value.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if res != ERROR_SUCCESS {
            return false;
        }
        u32::from_le_bytes(buf) == 1
    }
}

/// Re-launch the current executable with the `runas` verb to trigger UAC.
pub fn restart_as_admin() -> AppResult<()> {
    let exe = std::env::current_exe()?;
    let exe_w: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let verb_w: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns an HINSTANCE; a value > 32 indicates success.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(AppError::PermissionDenied(
            "ShellExecuteW runas failed".into(),
        ))
    }
}

#[allow(dead_code)]
fn _path_w(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_admin_returns_consistent() {
        let a = check_admin();
        let b = check_admin();
        assert_eq!(a.is_admin, b.is_admin);
        assert_eq!(a.can_symlink, b.can_symlink);
    }
}