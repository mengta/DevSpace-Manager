<script setup lang="ts">
import { onMounted, ref, computed, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";

import AlertBar from "@/components/AlertBar.vue";
import ProgressBar from "@/components/ProgressBar.vue";
import { useSystemStore } from "@/stores/system";
import { useMigrateStore } from "@/stores/migrate";
import { useTaskStore } from "@/stores/task";
import { useToast } from "@/composables/useToast";
import { useEvents } from "@/composables/useEvents";
import type { TaskCompletedPayload } from "@/composables/useEvents";
import { formatBytes, formatSpeed } from "@/utils/format";
import {
  MigrationMethod,
  VerifyLevel,
  SourceHandling,
  ToolType,
  TaskStatus,
  type HealthState,
  type MigrationTask,
  type TaskProgress,
} from "@/types";
import { useEnv } from "@/composables/useEnv";
import { useI18n } from "@/i18n";

const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const systemStore = useSystemStore();
const migrateStore = useMigrateStore();
const taskStore = useTaskStore();
const toast = useToast();
const events = useEvents();

const sourcePath = ref("");
const targetDrive = ref("");
const tool = ref<ToolType>(ToolType.Docker);
const method = ref<MigrationMethod>(MigrationMethod.OfficialConfig);
const verifyLevel = ref<VerifyLevel>(VerifyLevel.Quick);
const sourceHandling = ref<SourceHandling>(SourceHandling.Keep);
const targetPath = ref("");
const starting = ref(false);
const currentTask = ref<MigrationTask | null>(null);
const envApi = useEnv();

// Default target directory: <target drive>\<source directory name>.
watch([targetDrive, sourcePath], ([drive, src]) => {
  if (!drive) {
    targetPath.value = "";
    return;
  }
  const name = src ? src.split(/[\\/]/).filter(Boolean).pop() || "target" : "target";
  targetPath.value = `${drive}\\${name}`;
}, { immediate: true });

onMounted(async () => {
  await systemStore.loadDisks();
  const nonSystem = systemStore.disks.find((d) => !d.is_system && !d.unavailable);
  if (nonSystem) targetDrive.value = nonSystem.drive_letter;
  if (route.query.sourcePath) sourcePath.value = route.query.sourcePath as string;
  if (route.query.tool) tool.value = route.query.tool as ToolType;
  await resumeRunningTask();
});

const methodOptions = computed(() => {
  const all: { value: MigrationMethod; label: string }[] = [
    { value: MigrationMethod.OfficialConfig, label: "官方配置" },
    { value: MigrationMethod.Junction, label: "Junction 链接" },
    { value: MigrationMethod.Symlink, label: "符号链接" },
    { value: MigrationMethod.FileCopy, label: "文件复制" },
  ];
  return all;
});

const canStart = computed(
  () =>
    !!sourcePath.value &&
    !!targetDrive.value &&
    !!targetPath.value &&
    migrateStore.precheck?.passed === true &&
    !migrateStore.running
);

const resultTone = computed(() =>
  migrateStore.lastResult === "completed"
    ? "success"
    : migrateStore.lastResult === "rolled_back"
      ? "warning"
      : "danger"
);

const resultText = computed(() => {
  switch (migrateStore.lastResult) {
    case "completed":
      return "迁移已完成，数据已在新目录生效。如需撤销请前往「迁移任务」页回滚。";
    case "rolled_back":
      return "迁移失败，已自动回滚，原目录数据完好。可调整配置后重试。";
    case "failed":
      return "迁移失败，原目录数据完好。可调整配置后重试。";
    default:
      return "";
  }
});

async function runPrecheck() {
  if (!sourcePath.value || !targetDrive.value) return;
  try {
    await migrateStore.runPrecheck(sourcePath.value, targetDrive.value, method.value);
    await migrateStore.detectOccupancy(sourcePath.value);
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function killOccupants() {
  const pids = migrateStore.occupants.map((o) => o.pid);
  if (pids.length === 0) return;
  try {
    await migrateStore.killOccupants(pids);
    toast.success("已终止占用进程");
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function verifyTool() {
  try {
    const state: HealthState = await envApi.healthCheck(tool.value);
    if (state === "Healthy") {
      toast.success(`迁移后验证通过：${tool.value} 运行正常`);
    } else {
      toast.warning(`迁移已完成，但 ${tool.value} 验证未通过（配置可能需重启终端后生效）`);
    }
  } catch {
    /* verification is best-effort */
  }
}

/** Register live progress listeners. Reused by both a fresh start and the
 *  on-mount recovery of an in-flight task. */
async function setupEventHandlers() {
  await events.start({
    onTaskProgress: (p: TaskProgress) => {
      if (!currentTask.value || currentTask.value.id !== p.task_id) {
        currentTask.value = {
          id: p.task_id,
          source_path: sourcePath.value,
          target_path: targetPath.value,
          target_drive: targetDrive.value,
          tool: tool.value,
          method: method.value,
          verify_level: verifyLevel.value,
          source_handling: sourceHandling.value,
          status: TaskStatus.Running,
          state: p.state,
          total_bytes: p.total_bytes,
          processed_bytes: p.processed_bytes,
          file_count: p.file_count,
          processed_files: p.processed_files,
          speed_bps: p.speed_bps,
          started_at: null,
          finished_at: null,
          snapshot_id: null,
          error_message: null,
        };
        return;
      }
      currentTask.value.processed_bytes = p.processed_bytes;
      currentTask.value.processed_files = p.processed_files;
      currentTask.value.total_bytes = p.total_bytes;
      currentTask.value.file_count = p.file_count;
      currentTask.value.speed_bps = p.speed_bps;
      currentTask.value.state = p.state;
    },
    onTaskCompleted: (p: TaskCompletedPayload) => {
      const status = (p.status || "").toLowerCase();
      if (status === "completed") {
        toast.success(p.message || "迁移完成");
        migrateStore.setFinished("completed");
        verifyTool();
      } else if (status === "rolled_back") {
        toast.warning(p.message || "迁移失败，已自动回滚，原目录数据已恢复");
        migrateStore.setFinished("rolled_back");
      } else {
        toast.error(p.message || "迁移失败");
        migrateStore.setFinished("failed");
      }
      // Refresh the persisted task so the progress card shows the final state.
      taskStore.select(p.task_id).catch(() => {});
    },
  });
}

async function startMigration() {
  starting.value = true;
  try {
    const taskId = await migrateStore.start({
      source_path: sourcePath.value,
      target_drive: targetDrive.value,
      target_path: targetPath.value || null,
      tool: tool.value,
      method: method.value,
      verify_level: verifyLevel.value,
      source_handling: sourceHandling.value,
    });
    toast.success(`迁移任务已启动: ${taskId}`);
    await setupEventHandlers();
    await taskStore.select(taskId);
    currentTask.value = taskStore.selected;
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    starting.value = false;
  }
}

/** When the page (re)opens while a saga is still running in the background,
 *  restore the progress view instead of allowing a second start. */
async function resumeRunningTask() {
  if (!sourcePath.value) return;
  await taskStore.load({ status: TaskStatus.Running, limit: 20 });
  const active = taskStore.tasks.find((t) => t.source_path === sourcePath.value);
  if (!active) return;
  migrateStore.resumeRunning(active.id);
  toast.info("检测到该目录的迁移仍在进行中，已恢复进度显示");
  await setupEventHandlers();
  await taskStore.select(active.id);
  currentTask.value = taskStore.selected;
}

watch(currentTask, (t) => {
  if (t) taskStore.upsert(t);
});
</script>

<template>
  <div class="migrate-page">
    <div class="migrate-page__head">
      <Button variant="ghost" size="sm" @click="router.push('/scan')">
        ← {{ t("migrate.back") }}
      </Button>
      <h2 class="page-title">{{ t("migrate.title") }}</h2>
    </div>

    <div class="migrate-layout">
      <Card title="迁移配置" class="config-card">
        <div class="form">
          <label class="form-row">
            <span class="form-label">源路径</span>
            <input v-model="sourcePath" class="form-input" placeholder="如 C:\Users\...\AppData\Local\npm-cache" />
          </label>

          <label class="form-row">
            <span class="form-label">目标磁盘</span>
            <select v-model="targetDrive" class="form-input">
              <option value="">请选择</option>
              <option v-for="d in systemStore.disks.filter((x) => !x.unavailable)" :key="d.drive_letter" :value="d.drive_letter">
                {{ d.drive_letter }} (可用 {{ formatBytes(d.free_bytes) }})
              </option>
            </select>
          </label>

          <label class="form-row">
            <span class="form-label">目标目录</span>
            <input v-model="targetPath" class="form-input" placeholder="迁移后数据存放的完整路径" />
          </label>

          <label class="form-row">
            <span class="form-label">开发工具</span>
            <select v-model="tool" class="form-input">
              <option v-for="t in Object.values(ToolType)" :key="t" :value="t">{{ t }}</option>
            </select>
          </label>

          <label class="form-row">
            <span class="form-label">迁移策略</span>
            <select v-model="method" class="form-input">
              <option v-for="o in methodOptions" :key="o.value" :value="o.value">{{ o.label }}</option>
            </select>
          </label>

          <label class="form-row">
            <span class="form-label">校验级别</span>
            <select v-model="verifyLevel" class="form-input">
              <option :value="VerifyLevel.Quick">快速校验</option>
              <option :value="VerifyLevel.Strict">严格校验（SHA256）</option>
            </select>
          </label>

          <label class="form-row">
            <span class="form-label">源文件处理</span>
            <select v-model="sourceHandling" class="form-input">
              <option :value="SourceHandling.Keep">保留源文件</option>
              <option :value="SourceHandling.DeleteAfterConfirm">确认后删除</option>
              <option :value="SourceHandling.DeleteAndLink">删除并链接</option>
            </select>
          </label>

          <div class="form-actions">
            <Button variant="secondary" :loading="migrateStore.checking" @click="runPrecheck">
              前置检查
            </Button>
          </div>
        </div>
      </Card>

      <div class="migrate-side">
        <Card v-if="migrateStore.precheck" title="前置检查结果">
          <AlertBar :tone="migrateStore.precheck.passed ? 'success' : 'danger'">
            {{ migrateStore.precheck.passed ? "所有检查通过，可以迁移" : "存在未通过的检查项" }}
          </AlertBar>
          <div class="precheck-list">
            <div
              v-for="item in migrateStore.precheck.items"
              :key="item.key"
              class="precheck-item"
            >
              <span class="precheck-item__icon">{{ item.passed ? "✓" : "✕" }}</span>
              <span class="precheck-item__key">{{ item.key }}</span>
              <span v-if="item.reason" class="precheck-item__reason">{{ item.reason }}</span>
            </div>
          </div>
        </Card>

        <Card v-if="migrateStore.occupants.length > 0" title="进程占用">
          <AlertBar tone="warning">以下进程正在占用该目录，建议关闭后再迁移。</AlertBar>
          <div class="occupant-list">
            <div v-for="o in migrateStore.occupants" :key="o.pid" class="occupant-item">
              <span class="occupant-item__pid">PID {{ o.pid }}</span>
              <span class="occupant-item__name">{{ o.name }}</span>
            </div>
          </div>
          <Button variant="danger" size="sm" block @click="killOccupants">终止全部占用进程</Button>
        </Card>

        <Card v-if="currentTask" title="迁移进度">
          <div class="progress-info">
            <span>状态: {{ currentTask.state }}</span>
            <span>{{ formatBytes(currentTask.processed_bytes) }} / {{ formatBytes(currentTask.total_bytes) }}</span>
          </div>
          <ProgressBar
            :value="currentTask.processed_bytes"
            :max="currentTask.total_bytes"
            :status="currentTask.status === 'Failed' ? 'danger' : 'default'"
          />
          <div class="progress-meta">
            <span>{{ currentTask.processed_files }} / {{ currentTask.file_count }} 文件</span>
            <span>{{ formatSpeed(currentTask.speed_bps) }}</span>
          </div>
        </Card>

        <template v-if="!migrateStore.lastResult">
          <Button
            variant="primary"
            size="lg"
            block
            :disabled="!canStart || migrateStore.running"
            :loading="starting || migrateStore.running"
            @click="startMigration"
          >
            {{ migrateStore.running ? "迁移中…" : "开始迁移" }}
          </Button>
        </template>
        <template v-else>
          <AlertBar :tone="resultTone" class="result-bar">{{ resultText }}</AlertBar>
          <Button variant="secondary" block @click="migrateStore.reset()">
            重新配置迁移
          </Button>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.migrate-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.migrate-page__head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.page-title {
  margin: 0;
  font-size: var(--font-size-2xl);
  color: var(--text-bright);
}
.migrate-layout {
  display: grid;
  grid-template-columns: 1fr 380px;
  gap: var(--space-4);
  align-items: start;
}
.form {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.form-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.form-label {
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.form-input {
  padding: var(--space-2) var(--space-3);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
  font-size: var(--font-size-base);
  font-family: inherit;
}
.form-input:focus {
  outline: none;
  border-color: var(--border-focus);
}
.form-actions {
  display: flex;
  gap: var(--space-2);
  margin-top: var(--space-2);
}
.migrate-side {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.precheck-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  margin-top: var(--space-3);
}
.precheck-item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--font-size-sm);
}
.precheck-item__icon {
  width: 18px;
  text-align: center;
}
.precheck-item__key {
  color: var(--text-primary);
}
.precheck-item__reason {
  color: var(--text-muted);
  margin-left: auto;
}
.occupant-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  margin: var(--space-2) 0;
}
.occupant-item {
  display: flex;
  gap: var(--space-3);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.progress-info {
  display: flex;
  justify-content: space-between;
  margin-bottom: var(--space-2);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.progress-meta {
  display: flex;
  justify-content: space-between;
  margin-top: var(--space-2);
  font-size: var(--font-size-sm);
  color: var(--text-muted);
}
</style>