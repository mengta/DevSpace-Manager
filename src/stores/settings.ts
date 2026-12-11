import { defineStore } from "pinia";
import { ref } from "vue";
import { useSettings } from "@/composables/useSettings";
import type { DiskStrategy } from "@/types";

export const useSettingsStore = defineStore("settings", () => {
  const settingsApi = useSettings();
  const strategy = ref<DiskStrategy | null>(null);
  const protectedPaths = ref<string[]>([]);
  const loading = ref(false);

  async function load() {
    loading.value = true;
    try {
      strategy.value = await settingsApi.get();
      protectedPaths.value = await settingsApi.protectedPathsList();
    } finally {
      loading.value = false;
    }
  }

  async function save(s: DiskStrategy) {
    await settingsApi.update(s);
    strategy.value = s;
  }

  async function addProtectedPath(path: string) {
    protectedPaths.value = await settingsApi.protectedPathsAdd(path);
  }

  async function removeProtectedPath(path: string) {
    protectedPaths.value = await settingsApi.protectedPathsRemove(path);
  }

  return { strategy, protectedPaths, loading, load, save, addProtectedPath, removeProtectedPath };
});