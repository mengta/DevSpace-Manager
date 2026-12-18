import { invoke } from "@tauri-apps/api/core";
import type { DevEnvironment, DirClearResult, ToolType } from "@/types";

export function useScan() {
  return {
    default: () => invoke<DevEnvironment[]>("scan_default"),

    getCached: () => invoke<DevEnvironment[] | null>("scan_get_cached"),
    refresh: () => invoke<DevEnvironment[]>("scan_refresh"),
    // Per-component rescan: the fast state-refresh path after a
    // delete/migrate/cleanup (replaces the full scan_refresh for that flow).
    rescanTool: (tool: ToolType) => invoke<DevEnvironment>("rescan_tool", { tool }),
    // T1-05: structured result; `confirm` gates Dependency-type clears
    // (R1-06) — the backend guard is the actual safety boundary.
    clear: (path: string, confirm?: boolean) =>
      invoke<DirClearResult>("dir_clear", { path, confirm }),
  };
}