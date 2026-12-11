import { defineStore } from "pinia";
import { ref } from "vue";
import { useTask } from "@/composables/useTask";
import type { MigrationTask, TaskFilter, TaskLogEntry, TaskStatus, ToolType } from "@/types";

export const useTaskStore = defineStore("task", () => {
  const task = useTask();
  const tasks = ref<MigrationTask[]>([]);
  const selected = ref<MigrationTask | null>(null);
  const logs = ref<TaskLogEntry[]>([]);
  const loading = ref(false);

  async function load(filter?: { status?: TaskStatus; tool?: ToolType; limit?: number }) {
    loading.value = true;
    try {
      const f: TaskFilter = {
        status: filter?.status ?? null,
        tool: filter?.tool ?? null,
        limit: filter?.limit ?? null,
      };
      tasks.value = await task.list(f);
    } finally {
      loading.value = false;
    }
  }

  async function select(taskId: string) {
    selected.value = await task.detail(taskId);
    logs.value = await task.log(taskId);
  }

  async function exportLog(taskId: string, dest: string) {
    return task.exportLog(taskId, dest);
  }

  function upsert(t: MigrationTask) {
    const idx = tasks.value.findIndex((x) => x.id === t.id);
    if (idx >= 0) tasks.value[idx] = t;
    else tasks.value.unshift(t);
    if (selected.value?.id === t.id) selected.value = t;
  }

  return { tasks, selected, logs, loading, load, select, exportLog, upsert };
});