use std::path::{Path, PathBuf};

use crate::domain::config_rewriter::{backup, ConfigFileBackup};
use crate::error::AppResult;

/// Maven `settings.xml`: `%USERPROFILE%\.m2\settings.xml`
fn settings_xml() -> PathBuf {
    let home = crate::domain::config_rewriter::home_dir().to_string_lossy().to_string();
    PathBuf::from(home).join(".m2").join("settings.xml")
}

/// Rewrite `<localRepository>` to point at `target`.
pub fn rewrite(_source: &Path, target: &Path) -> AppResult<Vec<ConfigFileBackup>> {
    let cfg = settings_xml();
    let bak = backup(&cfg)?;
    let target_str = target.to_string_lossy().to_string();

    let content = if cfg.exists() {
        let text = std::fs::read_to_string(&cfg)?;
        set_local_repository(&text, &target_str)
    } else {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<settings>\n  <localRepository>{}</localRepository>\n</settings>\n",
            target_str
        )
    };
    if let Some(parent) = cfg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cfg, content)?;
    Ok(bak.into_iter().collect())
}

/// Insert or replace `<localRepository>` inside a settings.xml body.
fn set_local_repository(xml: &str, target: &str) -> String {
    if xml.contains("<localRepository>") {
        let re = regex_lite_replace(xml, "<localRepository>", "</localRepository>", target);
        re
    } else {
        xml.replacen("</settings>", &format!("  <localRepository>{}</localRepository>\n</settings>", target), 1)
    }
}

fn regex_lite_replace(input: &str, open: &str, close: &str, replacement: &str) -> String {
    if let (Some(start), Some(end)) = (input.find(open), input.find(close)) {
        let mut out = String::with_capacity(input.len());
        out.push_str(&input[..start + open.len()]);
        out.push_str(replacement);
        out.push_str(&input[end..]);
        out
    } else {
        input.to_string()
    }
}