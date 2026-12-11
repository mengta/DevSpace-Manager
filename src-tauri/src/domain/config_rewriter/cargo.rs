use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::{AppError, AppResult};

/// Cargo uses the `CARGO_HOME` env var (default `%USERPROFILE%\.cargo`).
/// We persist the new value into the user environment via the registry
/// (`HKCU\Environment`) so it survives reboot, and also write a `.cargo/config.toml`
/// marker for traceability.
fn cargo_home_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    PathBuf::from(home).join(".cargo")
}

/// Set `CARGO_HOME` to `target` in the user environment.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let target_str = target.to_string_lossy().to_string();
    set_user_env("CARGO_HOME", &target_str)?;

    // Touch a config.toml marker so the snapshot records it.
    let cfg = cargo_home_dir().join("config.toml");
    let bak = backup(&cfg)?;
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = String::new();
    if let Some(b) = &bak {
        text = String::from_utf8_lossy(&b.original_content).to_string();
    }
    if !text.contains("# devspace-managed") {
        text.push_str(&format!("\n# devspace-managed: CARGO_HOME={}\n", target_str));
    }
    std::fs::write(&cfg, text)?;
    Ok(bak.into_iter().collect())
}

/// Persist a user-scope environment variable via the Windows registry.
fn set_user_env(name: &str, value: &str) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_SZ,
    };

    let sub: Vec<u16> = "Environment"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let value_w: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut key = HKEY::default();
        let opened = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut key,
        );
        if opened.is_err() {
            return Err(AppError::PermissionDenied(format!(
                "无法打开 HKCU\\Environment: {:?}",
                opened
            )));
        }
        let data: Vec<u8> = value_w.iter().flat_map(|w| w.to_le_bytes()).collect();
        let res = RegSetValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            0,
            REG_SZ,
            Some(&data),
        );
        let _ = RegCloseKey(key);
        if res != ERROR_SUCCESS {
            return Err(AppError::IoError(format!("RegSetValueExW 失败: {:?}", res)));
        }
    }
    // Broadcast the change to the current process too.
    std::env::set_var(name, value);
    Ok(())
}