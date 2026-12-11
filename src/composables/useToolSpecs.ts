import { invoke } from "@tauri-apps/api/core";

/** One managed directory inside a tool spec. */
export interface ToolDirSpecInfo {
  dir_type: string;
  path: string;
  env_override: string | null;
  config_key: string | null;
}

/** Cleanup policy for a tool's caches. A tool may declare several. */
export interface ToolCleanupInfo {
  strategy: string;
  max_age_days: number | null;
  shell: string | null;
  /** Directory overrides for delete_stale (%VAR% templates). */
  dirs: string[] | null;
}

/** Spec for one development tool (mirrors Rust `specs::ToolSpec`). */
export interface ToolSpecInfo {
  tool: string;
  os: string;
  display_name: string;
  executable: string | null;
  supports_official_config: boolean;
  dirs: ToolDirSpecInfo[];
  env_setup_shell: string | null;
  verify_shell: string | null;
  verify_expect_contains: string | null;
  cleanups: ToolCleanupInfo[];
}

/** Root document of the tool spec JSON (mirrors Rust `specs::ToolSpecs`). */
export interface ToolSpecs {
  version: number;
  updated_at: number;
  tools: ToolSpecInfo[];
}

/** Access the JSON-driven tool specs (server-tunable cleanup policies). */
export function useToolSpecs() {
  return {
    get: () => invoke<ToolSpecs>("tool_specs_get"),
    importJson: (json: string) => invoke<void>("tool_specs_import", { json }),
  };
}