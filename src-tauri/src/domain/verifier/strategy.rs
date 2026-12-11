use std::path::Path;

use crate::domain::models::{VerifyLevel, VerifyReport};
use crate::error::AppResult;

/// Extension point for integrity verification.
pub trait VerifyStrategy: Send + Sync {
    fn level(&self) -> VerifyLevel;
    fn verify(&self, source: &Path, target: &Path) -> AppResult<VerifyReport>;
}

/// Pick the strategy for a level.
pub fn select(level: VerifyLevel) -> Box<dyn VerifyStrategy> {
    match level {
        VerifyLevel::Quick => Box::new(super::quick::QuickStrategy),
        VerifyLevel::Strict => Box::new(super::strict::StrictStrategy),
    }
}