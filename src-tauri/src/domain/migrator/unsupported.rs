use crate::domain::migrator::strategy::{
    MigrationContext, MigrationMethod, MigrationOutput, MigrationStrategy,
};
use crate::error::AppResult;

/// Placeholder strategy for platforms where a given method is unavailable
/// (e.g. NTFS Junctions outside Windows). Always fails so the Saga rolls
/// back cleanly instead of compiling out callers.
pub struct UnsupportedStrategy;

impl MigrationStrategy for UnsupportedStrategy {
    fn method(&self) -> MigrationMethod {
        MigrationMethod::Junction
    }

    fn execute(&self, _ctx: &MigrationContext) -> AppResult<MigrationOutput> {
        Err(crate::error::AppError::FsUnsupported(
            "该迁移策略仅支持 Windows/NTFS".into(),
        ))
    }
}