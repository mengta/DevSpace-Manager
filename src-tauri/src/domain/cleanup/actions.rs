//! Built-in whitelist registry for shell cleanup actions and probe commands
//! (T2-01, R2-07).
//!
//! External specs may only REFERENCE an `action_id`; they can never inject a
//! command string. Every action is a fixed executable name plus a fixed args
//! array — no string concatenation anywhere, so there is no injection surface.

use crate::domain::models::ToolType;

/// Where the bytes-freed measurement (before/after diff) comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureSource {
    /// Measure the tool's Cache-type spec directories.
    ToolCache(ToolType),
    /// No byte measurement is possible (docker prune acts on Data dirs —
    /// D2 final: report carries only the command output, bytes stay 0).
    None,
}

/// A built-in shell cleanup action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellAction {
    pub id: &'static str,
    pub exe: &'static str,
    pub args: &'static [&'static str],
    pub measure_source: MeasureSource,
}

/// A built-in probe command used by the batch-3 resolver to discover a
/// tool's real path (registered here in batch 2, executed in batch 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeAction {
    pub id: &'static str,
    pub exe: &'static str,
    pub args: &'static [&'static str],
}

/// All built-in shell cleanup actions (design 2.3.2 table).
pub const SHELL_ACTIONS: &[ShellAction] = &[
    ShellAction {
        id: "npm_cache_clean",
        exe: "npm",
        args: &["cache", "clean", "--force"],
        measure_source: MeasureSource::ToolCache(ToolType::Npm),
    },
    ShellAction {
        id: "pnpm_store_prune",
        exe: "pnpm",
        args: &["store", "prune"],
        measure_source: MeasureSource::ToolCache(ToolType::Pnpm),
    },
    ShellAction {
        id: "go_modcache_clean",
        exe: "go",
        args: &["clean", "-modcache"],
        measure_source: MeasureSource::ToolCache(ToolType::Go),
    },
    ShellAction {
        id: "uv_cache_clean",
        exe: "uv",
        args: &["cache", "clean"],
        measure_source: MeasureSource::ToolCache(ToolType::Uv),
    },
    ShellAction {
        id: "yarn_cache_clean",
        exe: "yarn",
        args: &["cache", "clean"],
        measure_source: MeasureSource::ToolCache(ToolType::Yarn),
    },
    ShellAction {
        id: "docker_system_prune",
        exe: "docker",
        args: &["system", "prune", "-f"],
        measure_source: MeasureSource::None,
    },
    ShellAction {
        id: "docker_builder_prune",
        exe: "docker",
        args: &["builder", "prune", "-f"],
        measure_source: MeasureSource::None,
    },
];

/// All built-in probe commands (design decision 5: shells and probes share
/// one registry mechanism — both are injection surfaces and both converge).
pub const PROBE_ACTIONS: &[ProbeAction] = &[
    ProbeAction {
        id: "npm_config_get_cache",
        exe: "npm",
        args: &["config", "get", "cache"],
    },
    ProbeAction {
        id: "pnpm_store_path",
        exe: "pnpm",
        args: &["store", "path"],
    },
];

/// Look up a shell action by id; unknown ids are refused (returns `None`).
pub fn lookup_shell_action(id: &str) -> Option<&'static ShellAction> {
    SHELL_ACTIONS.iter().find(|a| a.id == id)
}

/// Look up a probe command by id; unknown ids are refused.
pub fn lookup_probe_action(id: &str) -> Option<&'static ProbeAction> {
    PROBE_ACTIONS.iter().find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_action_resolves_to_fixed_exe_and_args() {
        assert!(!SHELL_ACTIONS.is_empty());
        for action in SHELL_ACTIONS {
            assert!(!action.id.is_empty());
            assert!(!action.exe.is_empty(), "action {} must name a fixed exe", action.id);
            assert!(!action.args.is_empty(), "action {} must have fixed args", action.id);
            // No command string is ever concatenated: exe and args are
            // separate static arrays by construction — assert no arg carries
            // shell operators.
            for arg in action.args {
                assert!(!arg.contains('&') && !arg.contains('|') && !arg.contains(';'),
                    "arg `{}` in {} looks like shell injection", arg, action.id);
            }
        }
    }

    #[test]
    fn every_probe_action_resolves() {
        assert!(lookup_probe_action("npm_config_get_cache").is_some());
        assert!(lookup_probe_action("pnpm_store_path").is_some());
        assert!(lookup_probe_action("npm_config_get_prefix").is_none(), "not whitelisted");
    }

    #[test]
    fn known_ids_resolve_and_unknown_ids_are_refused() {
        assert!(lookup_shell_action("npm_cache_clean").is_some());
        assert!(lookup_shell_action("docker_system_prune").is_some());
        assert!(lookup_shell_action("docker_builder_prune").is_some());
        assert!(lookup_shell_action("npm cache clean --force").is_none(),
            "a command string must never resolve as an id");
        assert!(lookup_shell_action("").is_none());
        assert!(lookup_shell_action("rm_rf_everything").is_none());
    }

    #[test]
    fn docker_prune_actions_have_no_measure_source() {
        // D2 final: docker acts on Data dirs — bytes stay unmeasured.
        assert_eq!(lookup_shell_action("docker_system_prune").unwrap().measure_source, MeasureSource::None);
        assert_eq!(lookup_shell_action("docker_builder_prune").unwrap().measure_source, MeasureSource::None);
        // npm measures its own Cache dirs.
        assert_eq!(
            lookup_shell_action("npm_cache_clean").unwrap().measure_source,
            MeasureSource::ToolCache(ToolType::Npm)
        );
    }
}