use serde::{Serialize, Serializer};
use std::fmt;

/// Unified error type for all DevSpace Manager operations.
///
/// Serializes to `{ code: string, message: string, details?: object }`
/// so the Vue frontend can map error codes to Chinese user-facing messages.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AppError {
    #[error("precondition check failed: {0}")]
    CheckFailed(String),

    #[error("resource occupied by process: {0}")]
    Occupied(String),

    #[error("insufficient disk space: {0}")]
    InsufficientSpace(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("filesystem unsupported: {0}")]
    FsUnsupported(String),

    #[error("migration failed: {0}")]
    MigrationFailed(String),

    #[error("verification failed: {0}")]
    VerifyFailed(String),

    #[error("snapshot corrupted: {0}")]
    SnapshotCorrupted(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("io error: {0}")]
    IoError(String),

    #[error("database error: {0}")]
    DbError(String),

    #[error("tool unhealthy: {0}")]
    ToolUnhealthy(String),

    #[error("safety policy rejected: {0}")]
    /// The safety guard chain refused the operation (ownership mismatch,
    /// protected path, forbidden DirType, missing confirmation).
    SafetyRejected(String),
}

impl AppError {
    /// Stable uppercase-snake error code used by the frontend for i18n mapping.
    pub fn code(&self) -> &'static str {
        match self {
            AppError::CheckFailed(_) => "CHECK_FAILED",
            AppError::Occupied(_) => "OCCUPIED",
            AppError::InsufficientSpace(_) => "INSUFFICIENT_SPACE",
            AppError::PermissionDenied(_) => "PERMISSION_DENIED",
            AppError::FsUnsupported(_) => "FS_UNSUPPORTED",
            AppError::MigrationFailed(_) => "MIGRATION_FAILED",
            AppError::VerifyFailed(_) => "VERIFY_FAILED",
            AppError::SnapshotCorrupted(_) => "SNAPSHOT_CORRUPTED",
            AppError::Conflict(_) => "CONFLICT",
            AppError::IoError(_) => "IO_ERROR",
            AppError::DbError(_) => "DB_ERROR",
            AppError::ToolUnhealthy(_) => "TOOL_UNHEALTHY",
            AppError::SafetyRejected(_) => "SAFETY_REJECTED",
        }
    }

    pub fn message(&self) -> String {
        format!("{}", self)
    }
}

/// Serialized error payload sent to the frontend over IPC.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ErrorPayload {
            code: self.code().to_string(),
            message: self.message(),
        }
        .serialize(serializer)
    }
}

impl fmt::Display for ErrorPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::IoError(err.to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::DbError(err.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::IoError(format!("json: {}", err))
    }
}

/// Convenience type alias used across the codebase.
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(AppError::CheckFailed("x".into()).code(), "CHECK_FAILED");
        assert_eq!(AppError::Occupied("x".into()).code(), "OCCUPIED");
        assert_eq!(AppError::InsufficientSpace("x".into()).code(), "INSUFFICIENT_SPACE");
        assert_eq!(AppError::PermissionDenied("x".into()).code(), "PERMISSION_DENIED");
        assert_eq!(AppError::FsUnsupported("x".into()).code(), "FS_UNSUPPORTED");
        assert_eq!(AppError::MigrationFailed("x".into()).code(), "MIGRATION_FAILED");
        assert_eq!(AppError::VerifyFailed("x".into()).code(), "VERIFY_FAILED");
        assert_eq!(AppError::SnapshotCorrupted("x".into()).code(), "SNAPSHOT_CORRUPTED");
        assert_eq!(AppError::Conflict("x".into()).code(), "CONFLICT");
        assert_eq!(AppError::IoError("x".into()).code(), "IO_ERROR");
        assert_eq!(AppError::DbError("x".into()).code(), "DB_ERROR");
        assert_eq!(AppError::ToolUnhealthy("x".into()).code(), "TOOL_UNHEALTHY");
        assert_eq!(AppError::SafetyRejected("x".into()).code(), "SAFETY_REJECTED");
    }

    #[test]
    fn error_serializes_to_payload() {
        let err = AppError::VerifyFailed("hash mismatch".into());
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("VERIFY_FAILED"));
        assert!(json.contains("hash mismatch"));
    }
}