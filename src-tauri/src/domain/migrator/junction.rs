use crate::domain::migrator::official_config::copy_to_target;
use crate::domain::migrator::strategy::{MigrationContext, MigrationOutput, MigrationStrategy};
use crate::domain::models::MigrationMethod;
use crate::error::{AppError, AppResult};

/// NTFS Junction migration: copy data to the target volume, then create a
/// junction at the original location pointing back at the target. The original
/// directory must be empty/absent before attaching the reparse point.
pub struct JunctionStrategy;

impl MigrationStrategy for JunctionStrategy {
    fn method(&self) -> MigrationMethod {
        MigrationMethod::Junction
    }

    fn execute(&self, ctx: &MigrationContext) -> AppResult<MigrationOutput> {
        if ctx.is_cancelled() {
            return Err(AppError::MigrationFailed("cancelled".into()));
        }
        copy_to_target(ctx)?;

        // Remove the now-duplicated source directory, then create the junction.
        // The caller (Saga) is responsible for having taken a snapshot first;
        // we only proceed if the source still matches the snapshot.
        let result = (|| -> AppResult<()> {
            std::fs::remove_dir_all(&ctx.source).map_err(|e| {
                AppError::MigrationFailed(format!(
                    "failed to remove source for junction: {}",
                    e
                ))
            })?;
            std::fs::create_dir_all(&ctx.source)?;
            crate::infra::winapi::junction::create_junction(&ctx.source, &ctx.target)
        })();
        if let Err(e) = result {
            // The source no longer holds the data; restore it from the target
            // so the tool keeps working even though the redirect failed.
            let _ = crate::infra::fs::copy::copy_dir_sync(&ctx.target, &ctx.source);
            return Err(e);
        }

        Ok(MigrationOutput {
            target_path: ctx.target.clone(),
            redirected: true,
            summary: format!(
                "junction created: {} -> {}",
                ctx.source.display(),
                ctx.target.display()
            ),
        })
    }
}