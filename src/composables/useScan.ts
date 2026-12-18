import { invoke } from "@tauri-apps/api/core";
import type { DevEnvironment, DirClearResult } from "@/types";

export function useScan() {
  return {
    default: () => invoke<DevEnvironment[]>("scan_default"),

    getCached: () => invoke<DevEnvironment[] | null>("scan_get_cached"),
    refresh: () => invoke<DevEnvironment[]>("scan_refresh"),
    // T1-05: structured result; `confirm` gates Dependency-type clears
    // (R1-06) — the backend guard is the actual safety boundary.
    clear: (path: string, confirm?: boolean) =>
      invoke<DirClearResult>("dir_clear", { path, confirm }),
  };
}