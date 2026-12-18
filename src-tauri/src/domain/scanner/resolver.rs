//! Path resolution for tool directories (T3-01, R3-08~R3-12).
//!
//! Priority is Q4-final: user-set environment variable > command probe >
//! built-in default. Probes run through the T2-01 whitelist registry with a
//! 5-second timeout and only trust stdout that resolves to an existing
//! directory.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::domain::cleanup::actions::{lookup_probe_action, ProbeAction};
use crate::domain::models::ResolveSource;
use crate::domain::scanner::specs::ToolDirSpec;
use crate::domain::scanner::tool_table::expand_path;

/// Probe command timeout (R3-08).
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Built-in variable default values: when a template references a variable
/// that is unset, fall back to this table before giving up (R3-09).
fn var_defaults() -> &'static [(&'static str, &'static str)] {
    if cfg!(windows) {
        &[("CARGO_HOME", "%USERPROFILE%\\.cargo")]
    } else {
        &[("CARGO_HOME", "%HOME%/.cargo")]
    }
}

/// Final resolution of one spec directory.
#[derive(Debug, Clone)]
pub struct ResolvedDir {
    pub path: PathBuf,
    pub source: ResolveSource,
    pub exists: bool,
    /// Whitelisted probe id that produced the result, when source == Probed.
    pub probe_id: Option<String>,
}

/// Expand a template, substituting built-in defaults for unset variables.
pub fn expand_with_defaults(template: &str) -> Option<PathBuf> {
    let mut out = template.to_string();
    for (var, default) in var_defaults() {
        let ph = format!("%{}%", var);
        if out.contains(&ph) {
            let unset = std::env::var(var).map(|v| v.is_empty()).unwrap_or(true);
            if unset {
                out = out.replace(&ph, default);
            }
        }
    }
    expand_path(&out)
}

/// Run a whitelisted probe command with a hard 5s timeout, blocking.
/// stdout is trimmed and only trusted when it resolves to an existing dir.
fn run_probe_blocking(probe: &ProbeAction) -> Option<PathBuf> {
    let mut child = std::process::Command::new(probe.exe)
        .args(probe.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + PROBE_TIMEOUT;
    let output = loop {
        match child.try_wait() {
            Ok(Some(_status)) => break child.wait_with_output().ok()?,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    };
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() || stdout.contains('\n') {
        return None;
    }
    let p = Path::new(&stdout);
    if p.is_dir() {
        Some(p.to_path_buf())
    } else {
        None
    }
}

/// Probe results cached per probe id for the process lifetime: the guard
/// chain runs on every cleanup, and probes must never add seconds to it.
fn probe_cached(id: &str, probe: &ProbeAction) -> Option<PathBuf> {
    static CACHE: Mutex<Option<std::collections::HashMap<String, Option<PathBuf>>>> =
        Mutex::new(None);
    let mut guard = CACHE.lock().unwrap();
    let cache = guard.get_or_insert_with(std::collections::HashMap::new);
    if let Some(hit) = cache.get(id) {
        return hit.clone();
    }
    let result = run_probe_blocking(probe);
    cache.insert(id.to_string(), result.clone());
    result
}

/// The three resolution inputs, source-agnostic so both `ToolDirSpec`
/// (specs.rs) and `DirSpec` (tool_table.rs) can use the same logic.
#[derive(Debug, Clone, Copy)]
pub struct TieredInput<'a> {
    pub path: &'a str,
    pub env_override: Option<&'a str>,
    pub probe_id: Option<&'a str>,
}

impl<'a> From<&'a ToolDirSpec> for TieredInput<'a> {
    fn from(s: &'a ToolDirSpec) -> Self {
        TieredInput {
            path: &s.path,
            env_override: s.env_override.as_deref(),
            probe_id: s.probe_id.as_deref(),
        }
    }
}

/// Resolve through the three-tier priority (Q4 final): ① env override set
/// AND the target exists → Env; ② whitelisted probe succeeds → Probed;
/// ③ default template expansion (with the built-in defaults table) →
/// Inferred.
pub fn resolve_input(input: TieredInput) -> ResolvedDir {
    // Tier 1: env override (user-explicit) — only trusted when the target
    // really exists; a broken env value falls through to probing (R3-08).
    if let Some(var) = input.env_override {
        if let Ok(val) = std::env::var(var) {
            if !val.is_empty() {
                let p = PathBuf::from(&val);
                if p.is_dir() {
                    return ResolvedDir {
                        path: p,
                        source: ResolveSource::Env,
                        exists: true,
                        probe_id: None,
                    };
                }
            }
        }
    }

    // Tier 2: whitelisted probe.
    if let Some(id) = input.probe_id {
        if let Some(probe) = lookup_probe_action(id) {
            if let Some(p) = probe_cached(id, probe) {
                return ResolvedDir {
                    exists: true,
                    source: ResolveSource::Probed,
                    probe_id: Some(id.to_string()),
                    path: p,
                };
            }
        }
    }

    // Tier 3: default template with built-in variable defaults.
    let (path, exists) = match expand_with_defaults(input.path) {
        Some(p) => {
            let exists = p.is_dir();
            (p, exists)
        }
        None => (PathBuf::new(), false),
    };
    ResolvedDir { path, source: ResolveSource::Inferred, exists, probe_id: None }
}

/// ToolDirSpec convenience wrapper.
pub fn resolve_sync(spec: &ToolDirSpec) -> ResolvedDir {
    resolve_input(TieredInput::from(spec))
}

/// Async wrapper for scan contexts (probe runs off the async thread).
pub async fn resolve(spec: &ToolDirSpec) -> ResolvedDir {
    let spec_clone = spec.clone();
    tokio::task::spawn_blocking(move || resolve_sync(&spec_clone))
        .await
        .unwrap_or_else(|_| ResolvedDir {
            path: PathBuf::new(),
            source: ResolveSource::Inferred,
            exists: false,
            probe_id: None,
        })
}

/// ALL expansion results for one directory across the three sources, for the
/// guard ownership index (design 2.1.3-A: a union avoids missing stale data
/// at the default location after the user migrated the cache elsewhere).
pub fn resolve_all_sources_input(input: TieredInput) -> Vec<(PathBuf, ResolveSource)> {
    let mut out: Vec<(PathBuf, ResolveSource)> = Vec::new();

    // Env source.
    if let Some(var) = input.env_override {
        if let Ok(val) = std::env::var(var) {
            if !val.is_empty() {
                out.push((PathBuf::from(val), ResolveSource::Env));
            }
        }
    }

    // Probe source.
    if let Some(id) = input.probe_id {
        if let Some(probe) = lookup_probe_action(id) {
            if let Some(p) = probe_cached(id, probe) {
                out.push((p, ResolveSource::Probed));
            }
        }
    }

    // Default source.
    if let Some(p) = expand_with_defaults(input.path) {
        out.push((p, ResolveSource::Inferred));
    }

    // Dedup by path.
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|(p, _)| seen.insert(p.to_string_lossy().to_string()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::ResolveSource;

    fn spec(path: &str, env_override: Option<&str>, probe_id: Option<&str>) -> ToolDirSpec {
        ToolDirSpec {
            dir_type: "Cache".into(),
            path: path.into(),
            env_override: env_override.map(|s| s.into()),
            config_key: None,
            risk: None,
            probe_id: probe_id.map(|s| s.into()),
        }
    }

    #[test]
    fn expand_with_defaults_fills_unset_cargo_home() {
        // R3-09 groundwork: %CARGO_HOME% with the var unset expands to
        // %USERPROFILE%\.cargo (then the inner var expands too).
        if std::env::var("CARGO_HOME").map(|v| !v.is_empty()).unwrap_or(false) {
            return; // only meaningful when CARGO_HOME is unset
        }
        let p = expand_with_defaults("%CARGO_HOME%\\registry").expect("must resolve");
        let s = p.to_string_lossy();
        assert!(!s.contains('%'), "no unresolved placeholders: {s}");
        assert!(s.to_lowercase().ends_with("\\.cargo\\registry"), "{s}");
    }

    #[test]
    fn resolve_env_tier_wins_when_target_exists() {
        // Use TEMP as the env override — it always exists.
        let temp = std::env::temp_dir().to_string_lossy().to_string();
        std::env::set_var("DEVSPACE_TEST_CACHE_DIR", &temp);
        let s = spec("C:\\never\\exists", Some("DEVSPACE_TEST_CACHE_DIR"), None);
        let r = resolve_sync(&s);
        assert_eq!(r.source, ResolveSource::Env);
        assert!(r.exists);
        assert_eq!(r.path, PathBuf::from(&temp));
        std::env::remove_var("DEVSPACE_TEST_CACHE_DIR");
    }

    #[test]
    fn resolve_falls_through_broken_env_to_default() {
        // Env var set but pointing nowhere → fall through (Q4/R3-08).
        std::env::set_var("DEVSPACE_TEST_BROKEN_DIR", "Z:\\no\\such\\dir\\devspace");
        let s = spec("C:\\fallback\\target", Some("DEVSPACE_TEST_BROKEN_DIR"), None);
        let r = resolve_sync(&s);
        assert_eq!(r.source, ResolveSource::Inferred);
        std::env::remove_var("DEVSPACE_TEST_BROKEN_DIR");
    }

    #[test]
    fn resolve_default_tier_marks_inferred() {
        let s = spec("C:\\Users\\X\\.m2\\repository", None, None);
        let r = resolve_sync(&s);
        assert_eq!(r.source, ResolveSource::Inferred);
        assert_eq!(r.path, PathBuf::from("C:\\Users\\X\\.m2\\repository"));
        assert_eq!(r.exists, Path::new("C:\\Users\\X\\.m2\\repository").is_dir());
    }

    #[test]
    fn resolve_uses_probe_when_no_env() {
        // probe_id without env: pnpm store path resolves via the whitelist
        // (pnpm may not exist in CI — then we expect the Inferred fallback).
        let s = spec("%LOCALAPPDATA%\\pnpm\\store", None, Some("pnpm_store_path"));
        let r = resolve_sync(&s);
        assert!(matches!(r.source, ResolveSource::Probed | ResolveSource::Inferred));
        if r.source == ResolveSource::Probed {
            assert_eq!(r.probe_id.as_deref(), Some("pnpm_store_path"));
            assert!(r.exists);
        }
    }

    #[test]
    fn probe_cache_is_stable() {
        let probe = lookup_probe_action("npm_config_get_cache").unwrap();
        let a = probe_cached("npm_config_get_cache", probe);
        let b = probe_cached("npm_config_get_cache", probe);
        assert_eq!(a, b, "second call must come from the cache");
    }

    #[test]
    fn resolve_all_sources_covers_env_and_default() {
        let temp = std::env::temp_dir().to_string_lossy().to_string();
        std::env::set_var("DEVSPACE_TEST_UNION_DIR", &temp);
        let s = spec("C:\\default\\location", Some("DEVSPACE_TEST_UNION_DIR"), None);
        let all = resolve_all_sources_input(TieredInput::from(&s));
        let paths: Vec<_> = all.iter().map(|(p, _)| p.to_string_lossy().to_string()).collect();
        assert!(paths.iter().any(|p| p == &temp), "env source present: {paths:?}");
        assert!(paths.iter().any(|p| p == "C:\\default\\location"), "default source present");
        std::env::remove_var("DEVSPACE_TEST_UNION_DIR");
    }
}