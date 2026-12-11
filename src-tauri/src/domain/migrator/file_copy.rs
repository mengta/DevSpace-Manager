use crate::domain::migrator::official_config::copy_to_target;
use crate::domain::migrator::strategy::{MigrationContext, MigrationOutput, MigrationStrategy};
use crate::domain::models::MigrationMethod;
use crate::error::AppResult;

/// Plain file copy: relocate data without creating any redirect. The source is
/// left untouched (the caller decides source handling after verification).
pub struct FileCopyStrategy;

impl MigrationStrategy for FileCopyStrategy {
    fn method(&self) -> MigrationMethod {
        MigrationMethod::FileCopy
    }

    fn execute(&self, ctx: &MigrationContext) -> AppResult<MigrationOutput> {
        copy_to_target(ctx)?;
        Ok(MigrationOutput {
            target_path: ctx.target.clone(),
            redirected: false,
            summary: format!(
                "files copied: {} -> {}",
                ctx.source.display(),
                ctx.target.display()
            ),
        })
    }
}