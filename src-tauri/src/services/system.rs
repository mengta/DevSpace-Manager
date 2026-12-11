use crate::domain::models::{AdminStatus, AppMeta, DiskInfo};
use crate::error::AppResult;

pub fn check_admin() -> AdminStatus {
    crate::infra::winapi::privilege::check_admin()
}

pub fn restart_as_admin() -> AppResult<()> {
    crate::infra::winapi::privilege::restart_as_admin()
}

pub fn list_disks() -> AppResult<Vec<DiskInfo>> {
    crate::infra::winapi::disk::list_disks()
}

pub fn app_meta() -> AppMeta {
    AppMeta {
        version: env!("CARGO_PKG_VERSION").to_string(),
        license: "MIT".to_string(),
        project_url: "https://github.com/devspace-manager/devspace-manager".to_string(),
    }
}