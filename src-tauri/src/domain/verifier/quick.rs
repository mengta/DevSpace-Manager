use std::path::Path;

use crate::domain::models::{VerifyLevel, VerifyMismatch, VerifyReport};
use crate::domain::verifier::strategy::VerifyStrategy;
use crate::error::AppResult;

/// Quick verification: compare file count and per-file sizes only.
pub struct QuickStrategy;

impl VerifyStrategy for QuickStrategy {
    fn level(&self) -> VerifyLevel {
        VerifyLevel::Quick
    }

    fn verify(&self, source: &Path, target: &Path) -> AppResult<VerifyReport> {
        let src_entries = crate::infra::fs::walk::walk(source, &[])?;
        let tgt_entries = crate::infra::fs::walk::walk(target, &[])?;

        let mut mismatches = Vec::new();
        let src_files: std::collections::HashMap<&String, &crate::infra::fs::walk::FileEntry> =
            src_entries.iter().filter(|e| !e.is_dir).map(|e| (&e.relative_path, e)).collect();

        for tgt in &tgt_entries {
            if tgt.is_dir {
                continue;
            }
            match src_files.get(&tgt.relative_path) {
                Some(src) => {
                    if src.size != tgt.size {
                        mismatches.push(VerifyMismatch {
                            relative_path: tgt.relative_path.clone(),
                            source_size: src.size,
                            target_size: tgt.size,
                            source_hash: None,
                            target_hash: None,
                        });
                    }
                }
                None => {
                    mismatches.push(VerifyMismatch {
                        relative_path: tgt.relative_path.clone(),
                        source_size: 0,
                        target_size: tgt.size,
                        source_hash: None,
                        target_hash: None,
                    });
                }
            }
        }
        // Files present in source but missing in target.
        let tgt_paths: std::collections::HashSet<&String> =
            tgt_entries.iter().filter(|e| !e.is_dir).map(|e| &e.relative_path).collect();
        for src in &src_entries {
            if src.is_dir || tgt_paths.contains(&src.relative_path) {
                continue;
            }
            mismatches.push(VerifyMismatch {
                relative_path: src.relative_path.clone(),
                source_size: src.size,
                target_size: 0,
                source_hash: None,
                target_hash: None,
            });
        }

        Ok(VerifyReport {
            passed: mismatches.is_empty(),
            level: VerifyLevel::Quick,
            mismatches,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_verify_identical_dirs_passes() {
        let root = std::env::temp_dir().join("devspace_verify_quick");
        let src = root.join("src");
        let tgt = root.join("tgt");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&tgt).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        std::fs::write(tgt.join("a.txt"), b"hello").unwrap();
        let report = QuickStrategy.verify(&src, &tgt).unwrap();
        assert!(report.passed);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn quick_verify_size_mismatch_fails() {
        let root = std::env::temp_dir().join("devspace_verify_quick2");
        let src = root.join("src");
        let tgt = root.join("tgt");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&tgt).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        std::fs::write(tgt.join("a.txt"), b"hello!!").unwrap();
        let report = QuickStrategy.verify(&src, &tgt).unwrap();
        assert!(!report.passed);
        let _ = std::fs::remove_dir_all(&root);
    }
}