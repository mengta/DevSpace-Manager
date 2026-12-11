import { defineStore } from "pinia";
import { ref } from "vue";
import { useScan } from "@/composables/useScan";
import type { DevEnvironment } from "@/types";

export const useScanStore = defineStore("scan", () => {
  const scan = useScan();
  const environments = ref<DevEnvironment[]>([]);
  const scanning = ref(false);
  const lastError = ref<string | null>(null);

  async function run() {
    scanning.value = true;
    lastError.value = null;
    try {
      environments.value = await scan.default();
    } catch (e) {
      lastError.value = (e as Error).message;
    } finally {
      scanning.value = false;
    }
  }

  async function refresh() {
    environments.value = await scan.refresh();
  }

  async function clear(path: string) {
    return scan.clear(path);
  }

  async function loadCached() {
    const cached = await scan.getCached();
    if (cached) environments.value = cached;
  }

  return { environments, scanning, lastError, run, refresh, clear, loadCached };
});