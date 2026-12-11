import { defineStore } from "pinia";
import { ref } from "vue";
import { useMigrate } from "@/composables/useMigrate";
import type {
  MigrateRequest,
  PrecheckReport,
  OccupyingProcessInfo,
  MigrationMethod,
} from "@/types";

export type MigrationResult = "completed" | "rolled_back" | "failed";

export const useMigrateStore = defineStore("migrate", () => {
  const mig = useMigrate();
  const precheck = ref<PrecheckReport | null>(null);
  const occupants = ref<OccupyingProcessInfo[]>([]);
  const currentTaskId = ref<string | null>(null);
  const checking = ref(false);
  /** True while a saga is running in the background (survives page switches). */
  const running = ref(false);
  /** Final outcome of the last saga, shown as a terminal state in the UI. */
  const lastResult = ref<MigrationResult | null>(null);

  async function runPrecheck(
    sourcePath: string,
    targetDrive: string,
    method: MigrationMethod
  ) {
    checking.value = true;
    try {
      precheck.value = await mig.precheck(sourcePath, targetDrive, method);
    } finally {
      checking.value = false;
    }
  }

  async function detectOccupancy(sourcePath: string) {
    occupants.value = await mig.detectOccupancy(sourcePath);
  }

  async function killOccupants(pids: number[]) {
    await mig.killProcesses(pids);
    occupants.value = occupants.value.filter((o) => !pids.includes(o.pid));
  }

  async function start(request: MigrateRequest) {
    running.value = true;
    lastResult.value = null;
    try {
      currentTaskId.value = await mig.start(request);
      return currentTaskId.value;
    } catch (e) {
      running.value = false;
      throw e;
    }
  }

  /** Called by the page when the completed/failed event arrives. */
  function setFinished(result: MigrationResult) {
    running.value = false;
    lastResult.value = result;
  }

  /** Called by the page when it detects an in-flight task on mount. */
  function resumeRunning(taskId: string | null) {
    running.value = true;
    lastResult.value = null;
    if (taskId) currentTaskId.value = taskId;
  }

  async function cancel(taskId: string) {
    await mig.cancel(taskId);
  }

  async function retry(taskId: string) {
    await mig.retry(taskId);
  }

  async function resume(taskId: string) {
    await mig.resume(taskId);
  }

  function reset() {
    precheck.value = null;
    occupants.value = [];
    currentTaskId.value = null;
    running.value = false;
    lastResult.value = null;
  }

  return {
    precheck,
    occupants,
    currentTaskId,
    checking,
    running,
    lastResult,
    runPrecheck,
    detectOccupancy,
    killOccupants,
    start,
    setFinished,
    resumeRunning,
    cancel,
    retry,
    resume,
    reset,
  };
});