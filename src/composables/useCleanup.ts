import { invoke } from "@tauri-apps/api/core";
import type {
  CleanupItemReport,
  CleanupPreview,
  CleanupRequest,
  DirClearResult,
  ToolType,
} from "@/types";

/**
 * Batch-2 cleanup IPC surface (T2-04/T2-05):
 * - `preview` is read-only and never modifies the target directory;
 * - `execute` runs items serially, per-item audited, failures don't abort;
 * - `clear` keeps the dir_clear compatibility wrapper (T1-05).
 */
export function useCleanup() {
  return {
    preview: (tool: ToolType, path?: string | null) =>
      invoke<CleanupPreview>("cleanup_preview", { tool, path: path ?? null }),
    execute: (requests: CleanupRequest[]) =>
      invoke<CleanupItemReport[]>("cleanup_execute", { requests }),
    clear: (path: string, confirm?: boolean) =>
      invoke<DirClearResult>("dir_clear", { path, confirm }),
  };
}