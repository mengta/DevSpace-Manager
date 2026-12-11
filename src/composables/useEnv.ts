import { invoke } from "@tauri-apps/api/core";
import type {
  DevEnvironment,
  ToolType,
  HealthState,
  MigrateRequest,
} from "@/types";

/** Summary returned by a cleanup run. */
export interface CleanupReportInfo {
  mode: string;
  removed_files: number;
  removed_bytes: number;
  output: string;
}

export function useEnv() {
  return {
    list: () => invoke<DevEnvironment[]>("env_list"),
    detail: (tool: ToolType) => invoke<DevEnvironment>("env_detail", { tool }),
    healthCheck: (tool: ToolType) =>
      invoke<HealthState>("env_health_check", { tool }),
    migrate: (request: MigrateRequest) => invoke<string>("env_migrate", { request }),
    restore: (directoryId: string) =>
      invoke<void>("env_restore", { directoryId }),
    cleanup: (tool: ToolType) =>
      invoke<string>("env_cleanup", { tool }),
  };
}