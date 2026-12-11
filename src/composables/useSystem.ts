import { invoke } from "@tauri-apps/api/core";
import type { AdminStatus, AppMeta, DiskInfo } from "@/types";

export function useSystem() {
  return {
    checkAdmin: () => invoke<AdminStatus>("system_check_admin"),
    restartAsAdmin: () => invoke<void>("system_restart_as_admin"),
    listDisks: () => invoke<DiskInfo[]>("system_list_disks"),
    appMeta: () => invoke<AppMeta>("system_app_meta"),
  };
}