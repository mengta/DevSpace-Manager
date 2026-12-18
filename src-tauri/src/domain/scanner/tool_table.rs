use std::path::PathBuf;

use crate::domain::models::{DirType, ToolType};

/// Description of one managed directory for a tool.
#[derive(Debug, Clone)]
pub struct DirSpec {
    pub dir_type: DirType,
    /// Default path with env vars expanded (e.g. `%LOCALAPPDATA%\Docker`).
    pub default_path: String,
    /// Environment variable that overrides the path, if any.
    pub env_override: Option<String>,
    /// Config key name used when rewriting official config.
    pub config_key: Option<String>,
    /// Probe whitelist reference for the resolver (batch 3).
    pub probe_id: Option<String>,
}

/// Capability entry for one development tool.
#[derive(Debug, Clone)]
pub struct ToolCapability {
    pub tool: ToolType,
    pub display_name: String,
    /// Executable name used for health-check (e.g. `docker`).
    pub executable: Option<String>,
    /// Whether the tool supports official config migration.
    pub supports_official_config: bool,
    /// Directories this tool manages.
    pub directories: Vec<DirSpec>,
    /// Env var whose presence implies the tool is installed (optional).
    pub install_env_hint: Option<String>,
}

/// Expand `%VAR%` and leading `~` in a path string.
pub fn expand_path(raw: &str) -> Option<PathBuf> {
    let mut out = raw.to_string();
    // Replace %VAR% placeholders.
    for (name, val) in std::env::vars() {
        let placeholder = format!("%{}%", name);
        if out.contains(&placeholder) {
            out = out.replace(&placeholder, &val);
        }
    }
    if out.starts_with('~') {
        if let Some(home) = std::env::var_os("USERPROFILE") {
            out = format!("{}{}", home.to_string_lossy(), &out[1..]);
        }
    }
    if out.is_empty() || out.contains('%') {
        // Unresolved placeholder means the env var is unset.
        return None;
    }
    Some(PathBuf::from(out))
}

/// The built-in static capability table. Kept as reference/fallback; the
/// effective table comes from the JSON tool spec (see `tool_table`).
#[allow(dead_code)]
pub fn tool_table_builtin() -> Vec<ToolCapability> {
    vec![
        ToolCapability {
            tool: ToolType::Docker,
            display_name: "Docker".into(),
            executable: Some("docker".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![DirSpec {
                dir_type: DirType::Data,
                default_path: "%LOCALAPPDATA%\\Docker".into(),
                env_override: None,
                config_key: Some("data-root".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Maven,
            display_name: "Maven".into(),
            executable: Some("mvn".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![DirSpec {
                dir_type: DirType::Dependency,
                default_path: "%USERPROFILE%\\.m2\\repository".into(),
                env_override: None,
                config_key: Some("localRepository".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Gradle,
            display_name: "Gradle".into(),
            executable: Some("gradle".into()),
            supports_official_config: true,
            install_env_hint: Some("GRADLE_USER_HOME".into()),
            directories: vec![DirSpec {
                dir_type: DirType::Cache,
                default_path: "%USERPROFILE%\\.gradle".into(),
                env_override: Some("GRADLE_USER_HOME".into()),
                config_key: Some("gradle.user.home".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Node,
            display_name: "Node.js".into(),
            executable: Some("node".into()),
            supports_official_config: false,
            install_env_hint: None,
            directories: vec![],
        },
        ToolCapability {
            tool: ToolType::Npm,
            display_name: "npm".into(),
            executable: Some("npm".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![
                DirSpec {
                    dir_type: DirType::Cache,
                    default_path: "%APPDATA%\\npm-cache".into(),
                    env_override: Some("npm_config_cache".into()),
                    config_key: Some("cache".into()),
                    probe_id: None,
                },
                DirSpec {
                    dir_type: DirType::Dependency,
                    default_path: "%APPDATA%\\npm".into(),
                    env_override: Some("npm_config_prefix".into()),
                    config_key: Some("prefix".into()),
                    probe_id: None,
                },
            ],
        },
        ToolCapability {
            tool: ToolType::Pnpm,
            display_name: "pnpm".into(),
            executable: Some("pnpm".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![DirSpec {
                dir_type: DirType::Cache,
                default_path: "%LOCALAPPDATA%\\pnpm\\store".into(),
                env_override: Some("PNPM_HOME".into()),
                config_key: Some("store-dir".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Python,
            display_name: "Python".into(),
            executable: Some("python".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![DirSpec {
                dir_type: DirType::Cache,
                default_path: "%LOCALAPPDATA%\\pip\\Cache".into(),
                env_override: Some("PIP_CACHE_DIR".into()),
                config_key: Some("cache-dir".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Cargo,
            display_name: "Rust / Cargo".into(),
            executable: Some("cargo".into()),
            supports_official_config: true,
            install_env_hint: Some("CARGO_HOME".into()),
            directories: vec![DirSpec {
                dir_type: DirType::Cache,
                default_path: "%USERPROFILE%\\.cargo\\registry".into(),
                env_override: Some("CARGO_HOME".into()),
                config_key: Some("CARGO_HOME".into()),
                probe_id: None,
            }],
        },
        ToolCapability {
            tool: ToolType::Wsl,
            display_name: "WSL".into(),
            executable: Some("wsl".into()),
            supports_official_config: true,
            install_env_hint: None,
            directories: vec![DirSpec {
                dir_type: DirType::Data,
                default_path: "%LOCALAPPDATA%\\Packages\\CanonicalGroupLimited.UbuntuonWindows_79rhkp1fndgsc\\LocalState".into(),
                env_override: None,
                config_key: None,
                probe_id: None,
            }],
        },
    ]
}

/// The effective capability table, sourced from the JSON tool spec (built-in
/// default, or a user/server-provided override in the app data directory).
pub fn tool_table() -> Vec<ToolCapability> {
    crate::domain::scanner::specs::load()
        .tools
        .iter()
        .filter(|s| s.os == crate::domain::scanner::specs::current_os())
        .filter_map(|s| {
            let tool: ToolType = serde_json::from_str(&format!("\"{}\"", s.tool)).ok()?;
            Some(ToolCapability {
                tool,
                display_name: s.display_name.clone(),
                executable: s.executable.clone(),
                supports_official_config: s.supports_official_config,
                install_env_hint: s.dirs.iter().find_map(|d| d.env_override.clone()),
                directories: s
                    .dirs
                    .iter()
                    .map(|d| DirSpec {
                        dir_type: serde_json::from_str(&format!("\"{}\"", d.dir_type))
                            .unwrap_or(DirType::Cache),
                        default_path: d.path.clone(),
                        env_override: d.env_override.clone(),
                        config_key: d.config_key.clone(),
                        probe_id: d.probe_id.clone(),
                    })
                    .collect(),
            })
        })
        .collect()
}

/// Look up the capability for a single tool.
pub fn capability_for(tool: ToolType) -> Option<ToolCapability> {
    tool_table().into_iter().find(|c| c.tool == tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_covers_every_tool_of_current_os() {
        let table = tool_table();
        let expected = crate::domain::scanner::specs::load()
            .tools
            .iter()
            .filter(|t| t.os == crate::domain::scanner::specs::current_os())
            .count();
        assert_eq!(table.len(), expected);
    }

    // Docker only has a windows spec entry; its capability is undefined on
    // other platforms (the tool table filters by OS).
    #[cfg(windows)]
    #[test]
    fn docker_supports_official_config() {
        let cap = capability_for(ToolType::Docker).unwrap();
        assert!(cap.supports_official_config);
    }

    #[test]
    fn expand_path_resolves_env_templates() {
        // Windows template uses %APPDATA%, unix uses %HOME%.
        let template = if cfg!(windows) {
            "%APPDATA%\\npm-cache"
        } else {
            "%HOME%/.npm-cache"
        };
        let p = expand_path(template);
        assert!(p.is_some(), "template {template} must resolve");
        let s = p.unwrap().to_string_lossy().to_string();
        assert!(!s.contains('%'), "no unresolved placeholders left: {s}");
    }
}