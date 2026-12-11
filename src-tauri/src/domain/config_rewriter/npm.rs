use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::AppResult;

/// `.npmrc` location: `%USERPROFILE%\.npmrc`
fn npmrc() -> PathBuf {
    let home = crate::domain::config_rewriter::home_dir().to_string_lossy().to_string();
    PathBuf::from(home).join(".npmrc")
}

/// Decide which `.npmrc` key corresponds to the migrated directory.
/// Pure function so the routing decision is unit-testable without touching
/// the real user config.
fn keys_for_source(source_lower: &str) -> &'static str {
    if source_lower.contains("npm-cache") {
        "cache"
    } else {
        "prefix"
    }
}

/// Rewrite the npm config key matching the actually-migrated directory.
/// npm has two managed dirs (prefix & npm-cache); migrating one must not
/// silently repoint the other, so only the matching key is rewritten.
pub fn rewrite(source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = npmrc();
    let bak = backup(&cfg)?;
    let target_str = target.to_string_lossy().to_string();
    let mut lines: Vec<String> = if cfg.exists() {
        std::fs::read_to_string(&cfg)?
            .lines()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    let key = keys_for_source(&source.to_string_lossy().to_lowercase());
    set_kv(&mut lines, key, &target_str);
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, lines.join("\n") + "\n")?;
    Ok(bak.into_iter().collect())
}

fn set_kv(lines: &mut Vec<String>, key: &str, value: &str) {
    if let Some(line) = lines.iter_mut().find(|l| l.trim_start().starts_with(key)) {
        *line = format!("{}={}", key, value);
    } else {
        lines.push(format!("{}={}", key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_maps_to_cache_key() {
        assert_eq!(keys_for_source(r"c:\users\x\appdata\local\npm-cache"), "cache");
        assert_eq!(keys_for_source(r"d:\npm-cache"), "cache");
    }

    #[test]
    fn npm_root_maps_to_prefix_key() {
        assert_eq!(keys_for_source(r"c:\users\x\appdata\roaming\npm"), "prefix");
        assert_eq!(keys_for_source(r"d:\npm"), "prefix");
    }

    #[test]
    fn npm_cache_substring_does_not_leak_into_prefix_decision() {
        // "npm-cache" anywhere in the path wins over "npm".
        assert_eq!(keys_for_source(r"d:\npm\cache\npm-cache-x"), "cache");
    }

    #[test]
    fn set_kv_replaces_existing_line_and_appends_missing() {
        let mut lines = vec!["prefix=C:\\old".into(), "strict-ssl=false".into()];
        set_kv(&mut lines, "prefix", "D:\\new");
        assert_eq!(lines[0], "prefix=D:\\new");
        assert_eq!(lines[1], "strict-ssl=false");
        set_kv(&mut lines, "cache", "D:\\cache");
        assert_eq!(lines[2], "cache=D:\\cache");
    }
}