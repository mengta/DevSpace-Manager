use std::path::Path;

use crate::domain::models::{VerifyLevel, VerifyMismatch, VerifyReport};
use crate::domain::verifier::strategy::VerifyStrategy;
use crate::error::AppResult;

/// Strict verification: SHA-256 every file on both sides and compare.
pub struct StrictStrategy;

impl VerifyStrategy for StrictStrategy {
    fn level(&self) -> VerifyLevel {
        VerifyLevel::Strict
    }

    fn verify(&self, source: &Path, target: &Path) -> AppResult<VerifyReport> {
        let src_entries = crate::infra::fs::walk::walk(source, &[])?;
        let tgt_entries = crate::infra::fs::walk::walk(target, &[])?;

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| crate::error::AppError::IoError(e.to_string()))?;

        let mut mismatches = Vec::new();
        let src_files: std::collections::HashMap<&String, &crate::infra::fs::walk::FileEntry> =
            src_entries.iter().filter(|e| !e.is_dir).map(|e| (&e.relative_path, e)).collect();

        for tgt in &tgt_entries {
            if tgt.is_dir {
                continue;
            }
            let tgt_path = target.join(&tgt.relative_path);
            let tgt_hash = rt.block_on(crate::infra::fs::hash::sha256_file(&tgt_path)).ok();
            match src_files.get(&tgt.relative_path) {
                Some(src) => {
                    let src_path = source.join(&src.relative_path);
                    let src_hash = rt.block_on(crate::infra::fs::hash::sha256_file(&src_path)).ok();
                    if src.size != tgt.size || src_hash != tgt_hash {
                        mismatches.push(VerifyMismatch {
                            relative_path: tgt.relative_path.clone(),
                            source_size: src.size,
                            target_size: tgt.size,
                            source_hash: src_hash,
                            target_hash: tgt_hash,
                        });
                    }
                }
                None => {
                    mismatches.push(VerifyMismatch {
                        relative_path: tgt.relative_path.clone(),
                        source_size: 0,
                        target_size: tgt.size,
                        source_hash: None,
                        target_hash: tgt_hash,
                    });
                }
            }
        }

        let tgt_paths: std::collections::HashSet<&String> =
            tgt_entries.iter().filter(|e| !e.is_dir).map(|e| &e.relative_path).collect();
        for src in &src_entries {
            if src.is_dir || tgt_paths.contains(&src.relative_path) {
                continue;
            }
            let src_path = source.join(&src.relative_path);
            let src_hash = rt.block_on(crate::infra::fs::hash::sha256_file(&src_path)).ok();
            mismatches.push(VerifyMismatch {
                relative_path: src.relative_path.clone(),
                source_size: src.size,
                target_size: 0,
                source_hash: src_hash,
                target_hash: None,
            });
        }

        Ok(VerifyReport {
            passed: mismatches.is_empty(),
            level: VerifyLevel::Strict,
            mismatches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_verify_detects_content_change() {
        let root = std::env::temp_dir().join("devspace_verify_strict");
        let src = root.join("src");
        let tgt = root.join("tgt");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&tgt).unwrap();
        // Same size, different content -> quick passes, strict fails.
        std::fs::write(src.join("a.txt"), b"abcd").unwrap();
        std::fs::write(tgt.join("a.txt"), b"dcba").unwrap();
        let report = StrictStrategy.verify(&src, &tgt).unwrap();
        assert!(!report.passed);
        let _ = std::fs::remove_dir_all(&root);
    }
}