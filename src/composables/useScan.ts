import { invoke } from "@tauri-apps/api/core";
import type { DevEnvironment } from "@/types";

export function useScan() {
  return {
    default: () => invoke<DevEnvironment[]>("scan_default"),

    getCached: () => invoke<DevEnvironment[] | null>("scan_get_cached"),
    refresh: () => invoke<DevEnvironment[]>("scan_refresh"),
    clear: (path: string) => invoke<string>("dir_clear", { path }),
  };
}