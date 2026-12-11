import { defineStore } from "pinia";
import { ref } from "vue";
import { useDashboard } from "@/composables/useDashboard";
import type { DashboardOverview } from "@/types";

export const useDashboardStore = defineStore("dashboard", () => {
  const dash = useDashboard();
  const overview = ref<DashboardOverview | null>(null);
  const loading = ref(false);
  const lastError = ref<string | null>(null);

  async function load() {
    loading.value = true;
    lastError.value = null;
    try {
      overview.value = await dash.overview();
    } catch (e) {
      lastError.value = (e as Error).message;
    } finally {
      loading.value = false;
    }
  }

  return { overview, loading, lastError, load };
});