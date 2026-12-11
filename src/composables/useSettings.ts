import { invoke } from "@tauri-apps/api/core";
import type { DiskStrategy } from "@/types";

export function useSettings() {
  return {
    get: () => invoke<DiskStrategy>("settings_get"),
    update: (strategy: DiskStrategy) =>
      invoke<void>("settings_update", { strategy }),
    protectedPathsAdd: (path: string) =>
      invoke<string[]>("settings_protected_paths_add", { path }),
    protectedPathsRemove: (path: string) =>
      invoke<string[]>("settings_protected_paths_remove", { path }),
    protectedPathsList: () =>
      invoke<string[]>("settings_protected_paths_list"),
  };
}