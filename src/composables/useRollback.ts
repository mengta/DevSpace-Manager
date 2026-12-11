import { invoke } from "@tauri-apps/api/core";
import type { RollbackSnapshot, SnapshotStatus } from "@/types";

export function useRollback() {
  return {
    listSnapshots: () => invoke<RollbackSnapshot[]>("rollback_list_snapshots"),
    execute: (snapshotId: string) =>
      invoke<void>("rollback_execute", { snapshotId }),
    verifySnapshot: (snapshotId: string) =>
      invoke<SnapshotStatus>("rollback_verify_snapshot", { snapshotId }),
    cleanup: () => invoke<void>("rollback_cleanup"),
  };
}