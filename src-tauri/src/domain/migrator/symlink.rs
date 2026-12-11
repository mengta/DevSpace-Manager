use crate::domain::migrator::official_config::copy_to_target;
use crate::domain::migrator::strategy::{MigrationContext, MigrationOutput, MigrationStrategy};
use crate::domain::models::MigrationMethod;
use crate::error::{AppError, AppResult};

/// Symlink migration: copy data to the target, then replace the source with a
/// symbolic link. Requires admin or developer mode (checked by the caller via
/// precheck).
pub struct SymlinkStrategy;

impl MigrationStrategy for SymlinkStrategy {
    fn method(&self) -> MigrationMethod {
        MigrationMethod::Symlink
    }

    fn execute(&self, ctx: &MigrationContext) -> AppResult<MigrationOutput> {
        if ctx.is_cancelled() {
            return Err(AppError::MigrationFailed("cancelled".into()));
        }
        copy_to_target(ctx)?;

        let result = (|| -> AppResult<()> {
            std::fs::remove_dir_all(&ctx.source).map_err(|e| {
                AppError::MigrationFailed(format!("failed to remove source for symlink: {}", e))
            })?;
            crate::infra::winapi::symlink::create_symlink(&ctx.source, &ctx.target, true)
        })();
        if let Err(e) = result {
            // The source no longer holds the data; restore it from the target.
            let _ = crate::infra::fs::copy::copy_dir_sync(&ctx.target, &ctx.source);
            return Err(e);
        }

        Ok(MigrationOutput {
            target_path: ctx.target.clone(),
            redirected: true,
            summary: format!(
                "symlink created: {} -> {}",
                ctx.source.display(),
                ctx.target.display()
            ),
        })
    }
}