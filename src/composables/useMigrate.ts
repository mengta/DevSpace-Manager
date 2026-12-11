import { invoke } from "@tauri-apps/api/core";
import type {
  MigrateRequest,
  PrecheckReport,
  OccupyingProcessInfo,
  MigrationMethod,
} from "@/types";

export function useMigrate() {
  return {
    precheck: (
      sourcePath: string,
      targetDrive: string,
      method: MigrationMethod
    ) =>
      invoke<PrecheckReport>("migrate_precheck", {
        sourcePath,
        targetDrive,
        method,
      }),
    detectOccupancy: (sourcePath: string) =>
      invoke<OccupyingProcessInfo[]>("migrate_detect_occupancy", { sourcePath }),
    killProcesses: (pids: number[]) =>
      invoke<void>("migrate_kill_processes", { pids }),
    start: (request: MigrateRequest) =>
      invoke<string>("migrate_start", { request }),
    cancel: (taskId: string) => invoke<void>("migrate_cancel", { taskId }),
    retry: (taskId: string) => invoke<void>("migrate_retry", { taskId }),
    resume: (taskId: string) => invoke<void>("migrate_resume", { taskId }),
  };
}