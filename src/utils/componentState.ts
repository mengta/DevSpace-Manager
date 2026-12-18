import { DirType, ScanStatus } from "@/types";
import type { ManagedDirectory, ToolType } from "@/types";

/**
 * Unified per-directory action state (single source of truth for the
 * delete/migrate buttons — ScanPage and EnvironmentsPage both derive from
 * this; no component-local visibility logic anymore).
 *
 *   available  cache present → delete/migrate allowed
 *   deleting   deletion in flight (delete button loading, migrate blocked)
 *   migrating  migration in flight (both blocked)
 *   rescanning the owning tool is being re-scanned (sizes not final yet)
 *   empty      cache emptied / already migrated → both buttons hidden
 *   error      last operation failed → show error + rescan entry
 */
export type DirActionState =
  | "available"
  | "deleting"
  | "migrating"
  | "rescanning"
  | "empty"
  | "error";

/** Operation locks + per-directory errors, owned by the scan store. */
export interface DirBusyState {
  /** Paths with a deletion in flight. */
  deleting: ReadonlySet<string>;
  /** Paths with a migration in flight. */
  migrating: ReadonlySet<string>;
  /** Tools currently being re-scanned. */
  rescanning: ReadonlySet<string>;
  /** path → last failed operation message. */
  errors: ReadonlyMap<string, string>;
}

/**
 * Derive the action state of one directory. Pure — testable without a store.
 *
 * `empty` requires a Completed scan: a Partial/Timeout scan with size 0 is a
 * lower bound, not proof of emptiness (R1-11), so those stay actionable.
 * An already-migrated directory also reports empty: its local residue is a
 * junction/kept stub, there is nothing to delete or migrate again.
 */
export function dirActionState(dir: ManagedDirectory, busy: DirBusyState): DirActionState {
  if (busy.deleting.has(dir.path)) return "deleting";
  if (busy.migrating.has(dir.path)) return "migrating";
  if (busy.errors.has(dir.path)) return "error";
  if (busy.rescanning.has(dir.tool)) return "rescanning";
  if (dir.migrated_to) return "empty";
  const status = dir.scan_status ?? ScanStatus.Completed;
  if (dir.size_bytes === 0 && status === ScanStatus.Completed) return "empty";
  return "available";
}

/** Whether the migrate action may start for this directory right now. */
export function canMigrate(dir: ManagedDirectory, busy: DirBusyState): boolean {
  return (
    dirActionState(dir, busy) === "available" &&
    dir.migratable &&
    dir.dir_type !== DirType.Data
  );
}

/** Whether the delete action may start for this directory right now. */
export function canDelete(dir: ManagedDirectory, busy: DirBusyState): boolean {
  return (
    dirActionState(dir, busy) === "available" &&
    clearButtonVisible(dir.dir_type)
  );
}

/** R1-08 policy mirror: which DirTypes expose a clear button at all. */
export function clearButtonVisible(dirType: DirType): boolean {
  return dirType !== DirType.Data;
}

/** Tool set involved in a batch of directories (for per-tool rescans). */
export function toolsOf(directories: { tool: ToolType }[]): ToolType[] {
  return [...new Set(directories.map((d) => d.tool))];
}