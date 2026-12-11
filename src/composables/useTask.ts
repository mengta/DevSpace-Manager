import { invoke } from "@tauri-apps/api/core";
import type { MigrationTask, TaskFilter, TaskLogEntry } from "@/types";

export function useTask() {
  return {
    list: (filter: TaskFilter) => invoke<MigrationTask[]>("task_list", { filter }),
    detail: (taskId: string) => invoke<MigrationTask>("task_detail", { taskId }),
    log: (taskId: string) => invoke<TaskLogEntry[]>("task_log", { taskId }),
    exportLog: (taskId: string, dest: string) =>
      invoke<string>("task_export_log", { taskId, dest }),
  };
}