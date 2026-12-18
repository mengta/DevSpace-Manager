import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { useScan } from "@/composables/useScan";
import { defaultSelectedIds } from "@/utils/clearPolicy";
import { toolsOf } from "@/utils/componentState";
import type {
  DevEnvironment,
  DirClearResult,
  ManagedDirectory,
  ToolType,
} from "@/types";
import { ScanStatus } from "@/types";

export const useScanStore = defineStore("scan", () => {
  const scan = useScan();
  const environments = ref<DevEnvironment[]>([]);
  const scanning = ref(false);
  const lastError = ref<string | null>(null);

  // ── Operation locks + per-directory errors (componentState contract) ─────
  /** Paths with a deletion in flight. A path can never be deleted twice. */
  const deletingDirs = ref<Set<string>>(new Set());
  /** Paths with a migration in flight. Delete and migrate share this lock. */
  const migratingDirs = ref<Set<string>>(new Set());
  /** Tools currently being re-scanned (their sizes are not final yet). */
  const rescanningTools = ref<Set<string>>(new Set());
  /** path → last failed operation message (cleared by a successful rescan). */
  const dirErrors = ref<Map<string, string>>(new Map());

  /** Snapshot consumed by dirActionState() — the single state model. */
  const busy = computed(() => ({
    deleting: deletingDirs.value,
    migrating: migratingDirs.value,
    rescanning: rescanningTools.value,
    errors: dirErrors.value,
  }));

  function isBusy(dir: Pick<ManagedDirectory, "path">): boolean {
    return deletingDirs.value.has(dir.path) || migratingDirs.value.has(dir.path);
  }

  // ── Batch-2 multi-select state (T2-06) ───────────────────────────────────
  const selectedIds = ref<Set<string>>(new Set());

  function recomputeDefaultSelection() {
    const all = environments.value.flatMap((e) => e.directories);
    selectedIds.value = defaultSelectedIds(all);
  }

  function toggleSelect(id: string) {
    const next = new Set(selectedIds.value);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedIds.value = next;
  }

  function isSelected(id: string): boolean {
    return selectedIds.value.has(id);
  }

  const selectedCount = computed(() => selectedIds.value.size);

  async function run() {
    scanning.value = true;
    lastError.value = null;
    try {
      environments.value = await scan.default();
      recomputeDefaultSelection();
    } catch (e) {
      lastError.value = (e as Error).message;
    } finally {
      scanning.value = false;
    }
  }

  async function refresh() {
    environments.value = await scan.refresh();
    recomputeDefaultSelection();
  }

  /** In-place update of one directory row (no full-array rebuild). */
  function updateDirByPath(path: string, fn: (d: ManagedDirectory) => void): void {
    for (const env of environments.value) {
      const d = env.directories.find((x) => x.path === path);
      if (d) {
        fn(d);
        return;
      }
    }
  }

  /**
   * Delete a cache directory with the full state-refresh pipeline:
   *   lock → dir_clear (disk-verified) → sync row to remaining_* →
   *   per-tool rescan → unlock.
   *
   * The store owns the pipeline, so page switches or component unmounts
   * never abort it. A failed delete records a per-path error and leaves the
   * cached size untouched (the UI must NOT show 0 on failure).
   */
  async function clear(path: string, confirm?: boolean): Promise<DirClearResult> {
    if (deletingDirs.value.has(path)) {
      throw new Error("duplicate delete: a deletion is already in flight for this path");
    }
    deletingDirs.value.add(path);
    dirErrors.value.delete(path);
    try {
      const result = await scan.clear(path, confirm);

      if (result.status === "empty") {
        // Path was already gone: nothing on disk, cache shows zero.
        updateDirByPath(path, (d) => {
          d.size_bytes = 0;
          d.scan_status = ScanStatus.Completed;
        });
        // Cache row is synced by the backend; a rescan is still cheap and
        // re-derives migratable/installed flags from the real disk state.
        await rescanTool(result.tool);
        return result;
      }

      // completed / partial / link_only: sync the VERIFIED residue first so
      // the UI shows truth immediately, then refine with a per-tool rescan.
      updateDirByPath(path, (d) => {
        d.size_bytes = result.remaining_bytes;
        d.scan_status = ScanStatus.Completed;
      });
      await rescanTool(result.tool);
      return result;
    } catch (e) {
      // Failure: keep the previous size and surface the error on this path.
      dirErrors.value.set(path, (e as Error).message);
      throw e;
    } finally {
      deletingDirs.value.delete(path);
    }
  }

  /**
   * Re-scan ONE component from disk and replace its store rows. Reuses the
   * same refresh path for delete / migrate / cleanup completions.
   */
  async function rescanTool(tool: ToolType): Promise<void> {
    if (rescanningTools.value.has(tool)) return; // one rescan per tool at a time
    rescanningTools.value.add(tool);
    try {
      const env = await scan.rescanTool(tool);
      const idx = environments.value.findIndex((e) => e.tool === tool);
      if (idx >= 0) environments.value[idx] = env;
      else environments.value.push(env);
      recomputeDefaultSelection();
      // A successful rescan resolves the pending errors of that tool.
      for (const p of [...dirErrors.value.keys()]) {
        if (env.directories.some((d) => d.path === p)) dirErrors.value.delete(p);
      }
    } finally {
      rescanningTools.value.delete(tool);
    }
  }

  /** Per-tool rescans for every tool touched by a batch operation. */
  async function rescanTools(tools: ToolType[]): Promise<void> {
    await Promise.allSettled(tools.map((t) => rescanTool(t)));
  }

  async function loadCached() {
    const cached = await scan.getCached();
    if (cached) {
      environments.value = cached;
      recomputeDefaultSelection();
    }
  }

  return {
    environments,
    scanning,
    lastError,
    selectedIds,
    selectedCount,
    busy,
    isBusy,
    deletingDirs,
    migratingDirs,
    rescanningTools,
    dirErrors,
    run,
    refresh,
    clear,
    rescanTool,
    rescanTools,
    loadCached,
    recomputeDefaultSelection,
    toggleSelect,
    isSelected,
  };
});

// toolsOf re-exported for callers building rescan lists (keeps one import site).
export { toolsOf };