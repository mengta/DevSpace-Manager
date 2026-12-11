import { defineStore } from "pinia";
import { ref } from "vue";
import { useSystem } from "@/composables/useSystem";
import type { AdminStatus, AppMeta, DiskInfo } from "@/types";

export const useSystemStore = defineStore("system", () => {
  const sys = useSystem();
  const admin = ref<AdminStatus | null>(null);
  const disks = ref<DiskInfo[]>([]);
  const meta = ref<AppMeta | null>(null);
  const loading = ref(false);

  async function loadAdmin() {
    admin.value = await sys.checkAdmin();
  }

  async function loadDisks() {
    disks.value = await sys.listDisks();
  }

  async function loadMeta() {
    meta.value = await sys.appMeta();
  }

  async function init() {
    loading.value = true;
    try {
      await Promise.all([loadAdmin(), loadDisks(), loadMeta()]);
    } finally {
      loading.value = false;
    }
  }

  async function restartAsAdmin() {
    await sys.restartAsAdmin();
  }

  return { admin, disks, meta, loading, init, loadAdmin, loadDisks, loadMeta, restartAsAdmin };
});