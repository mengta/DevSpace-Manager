import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { useScan } from "@/composables/useScan";
import { defaultSelectedIds } from "@/utils/clearPolicy";
import type { DevEnvironment, DirClearResult } from "@/types";

export const useScanStore = defineStore("scan", () => {
  const scan = useScan();
  const environments = ref<DevEnvironment[]>([]);
  const scanning = ref(false);
  const lastError = ref<string | null>(null);

  // Batch-2 multi-select state (T2-06). Defaults follow the D4 rule:
  // Cache+Completed pre-checked, Dependency manual, Data/incomplete excluded.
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

  async function clear(path: string, confirm?: boolean): Promise<DirClearResult> {
    return scan.clear(path, confirm);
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
    run,
    refresh,
    clear,
    loadCached,
    recomputeDefaultSelection,
    toggleSelect,
    isSelected,

  };
});