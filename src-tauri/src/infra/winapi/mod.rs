// Windows implementations.
#[cfg(windows)]
pub mod disk_win;
#[cfg(windows)]
pub mod junction;
#[cfg(windows)]
pub mod privilege_win;
#[cfg(windows)]
pub mod process_win;
#[cfg(windows)]
pub mod symlink_win;

// POSIX implementations (Linux/macOS).
#[cfg(not(windows))]
pub mod disk_posix;
#[cfg(not(windows))]
pub mod privilege_posix;
#[cfg(not(windows))]
pub mod process_posix;
#[cfg(not(windows))]
pub mod symlink_posix;

pub mod quiet;

/// Unified re-exports so callers can use `winapi::disk::…` etc. on every
/// platform without cfg scattered through the codebase.
pub mod disk {
    #[cfg(windows)]
    pub use super::disk_win::*;
    #[cfg(not(windows))]
    pub use super::disk_posix::*;
}

pub mod privilege {
    #[cfg(windows)]
    pub use super::privilege_win::*;
    #[cfg(not(windows))]
    pub use super::privilege_posix::*;
}

pub mod process {
    #[cfg(windows)]
    pub use super::process_win::*;
    #[cfg(not(windows))]
    pub use super::process_posix::*;
}

pub mod symlink {
    #[cfg(windows)]
    pub use super::symlink_win::*;
    #[cfg(not(windows))]
    pub use super::symlink_posix::*;
}