import { DirType, ScanStatus } from "@/types";
import type { ManagedDirectory } from "@/types";

export type ClearButtonVisibility = "shown" | "confirm" | "hidden";

/**
 * R1-08: clear-button display per DirType. Cache clears directly,
 * Dependency requires a second confirmation dialog, Data is hidden
 * entirely (the backend guard refuses it anyway — the UI mirrors policy,
 * it does not enforce it).
 */
export function clearButtonVisibility(dirType: DirType): ClearButtonVisibility {
  switch (dirType) {
    case DirType.Cache:
      return "shown";
    case DirType.Dependency:
      return "confirm";
    case DirType.Data:
      return "hidden";
  }
}

/**
 * R1-11: Partial/Timeout scans carry a lower-bound size — the UI must show
 * it as incomplete instead of pretending the value is exact.
 */
export function isIncompleteScan(status: ScanStatus): boolean {
  return status === ScanStatus.Partial || status === ScanStatus.Timeout;
}

/** Size label honouring scan completeness: `≈` prefix for partial stats. */
export function sizeDisplay(
  status: ScanStatus,
  sizeBytes: number,
  fmt: (n: number) => string
): string {
  return isIncompleteScan(status) ? `≈ ${fmt(sizeBytes)}` : fmt(sizeBytes);
}
/**
 * D4 final: whether a directory can take part in the batch cleanup at all.
 * Data dirs are excluded entirely; statistically-incomplete dirs are forced
 * out (backend skips them anyway — decision 14 double guard).
 */
export function isBatchSelectable(dir: {
  dir_type: DirType;
  scan_status?: ScanStatus;
}): boolean {
  const status = dir.scan_status ?? ScanStatus.Completed;
  return dir.dir_type !== DirType.Data && status === ScanStatus.Completed;
}

/**
 * D4 final: default batch selection — every Cache+Completed directory is
 * pre-checked; Dependency dirs need manual selection + confirmation; Data
 * and incomplete dirs can never be selected.
 */
export function defaultSelectedIds(directories: ManagedDirectory[]): Set<string> {
  const selected = new Set<string>();
  for (const dir of directories) {
    if (dir.dir_type === DirType.Cache && isBatchSelectable(dir)) {
      selected.add(dir.id);
    }
  }
  return selected;
}