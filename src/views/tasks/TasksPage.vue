<script setup lang="ts">
import { onMounted, ref, computed } from "vue";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import Dialog from "@/components/Dialog.vue";

import { useTaskStore } from "@/stores/task";
import { useRollback } from "@/composables/useRollback";
import { useToast } from "@/composables/useToast";
import { useI18n } from "@/i18n";
import { formatBytes, formatTimestamp, formatDuration } from "@/utils/format";
import {
  TaskStatus,
  ToolType,
  type MigrationTask,
  type RollbackSnapshot,
} from "@/types";

const taskStore = useTaskStore();
const rollback = useRollback();
const toast = useToast();
const { t: tr } = useI18n();

const filterStatus = ref<TaskStatus | null>(null);
const filterTool = ref<ToolType | null>(null);
const detailOpen = ref(false);
const rollbackOpen = ref(false);
const snapshots = ref<RollbackSnapshot[]>([]);
const selectedTask = ref<MigrationTask | null>(null);
const rollbackLoading = ref(false);

onMounted(() => taskStore.load({ limit: 50 }));

const statusOptions = computed(() => [
  { value: null, label: tr("tasks.status_all") },
  ...Object.values(TaskStatus).map((s) => ({ value: s, label: statusLabel(s) })),
]);

function statusLabel(s: TaskStatus): string {
  const map: Record<TaskStatus, string> = {
    [TaskStatus.Pending]: tr("tasks.st_pending"),
    [TaskStatus.Running]: tr("tasks.st_running"),
    [TaskStatus.Completed]: tr("tasks.st_completed"),
    [TaskStatus.Failed]: tr("tasks.st_failed"),
    [TaskStatus.Cancelled]: tr("tasks.st_cancelled"),
    [TaskStatus.Interrupted]: tr("tasks.st_interrupted"),
    [TaskStatus.RolledBack]: tr("tasks.st_rolled_back"),
  };
  return map[s] ?? s;
}

function statusTone(s: TaskStatus): "neutral" | "success" | "warning" | "danger" | "info" {
  switch (s) {
    case TaskStatus.Completed: return "success";
    case TaskStatus.Failed: return "danger";
    case TaskStatus.Running: return "info";
    case TaskStatus.Cancelled:
    case TaskStatus.Interrupted: return "warning";
    default: return "neutral";
  }
}

async function applyFilter() {
  await taskStore.load({
    status: filterStatus.value ?? undefined,
    tool: filterTool.value ?? undefined,
    limit: 50,
  });
}

async function openDetail(t: MigrationTask) {
  selectedTask.value = t;
  detailOpen.value = true;
  try {
    await taskStore.select(t.id);
    selectedTask.value = taskStore.selected;
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function cancelTask(t: MigrationTask) {
  try {
    const { useMigrate } = await import("@/composables/useMigrate");
    await useMigrate().cancel(t.id);
    toast.success("已请求取消");
    await taskStore.load({ limit: 50 });
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function retryTask(t: MigrationTask) {
  try {
    const { useMigrate } = await import("@/composables/useMigrate");
    await useMigrate().retry(t.id);
    toast.success("已重试");
    await taskStore.load({ limit: 50 });
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function openRollback() {
  rollbackLoading.value = true;
  rollbackOpen.value = true;
  try {
    snapshots.value = await rollback.listSnapshots();
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    rollbackLoading.value = false;
  }
}

async function executeRollback(snapshotId: string) {
  try {
    await rollback.execute(snapshotId);
    toast.success("回滚完成");
    rollbackOpen.value = false;
    await taskStore.load({ limit: 50 });
  } catch (e) {
    toast.error((e as Error).message);
  }
}
</script>

<template>
  <div class="tasks-page">
    <div class="tasks-page__head">
      <h2 class="page-title">{{ tr("tasks.title") }}</h2>
      <div class="head-actions">
        <Button variant="secondary" @click="openRollback">{{ tr("tasks.rollback_mgmt") }}</Button>
        <Button variant="secondary" @click="taskStore.load({ limit: 50 })">{{ tr("common.refresh") }}</Button>
      </div>
    </div>

    <Card :title="tr('tasks.filters')">
      <div class="filters">
        <label class="filter-row">
          <span class="filter-label">{{ tr("common.status") }}</span>
          <select v-model="filterStatus" class="filter-input" @change="applyFilter">
            <option v-for="o in statusOptions" :key="String(o.value)" :value="o.value">{{ o.label }}</option>
          </select>
        </label>
        <label class="filter-row">
          <span class="filter-label">{{ tr("common.tool") }}</span>
          <select v-model="filterTool" class="filter-input" @change="applyFilter">
            <option :value="null">{{ tr("tasks.tool_all") }}</option>
            <option v-for="t2 in Object.values(ToolType)" :key="t2" :value="t2">{{ t2 }}</option>
          </select>
        </label>
      </div>
    </Card>

    <Card :title="tr('tasks.list')">
      <div v-if="taskStore.tasks.length === 0" class="empty-hint">{{ tr("tasks.empty") }}</div>
      <div v-else class="task-list">
        <div class="task-list__head">
          <span>{{ tr("common.tool") }}</span>
          <span>{{ tr("tasks.source") }}</span>
          <span>{{ tr("common.target") }}</span>
          <span>{{ tr("tasks.size_col") }}</span>
          <span>{{ tr("common.status") }}</span>
          <span>{{ tr("tasks.time_col") }}</span>
          <span>{{ tr("common.actions") }}</span>
        </div>
        <div v-for="t in taskStore.tasks" :key="t.id" class="task-list__row" @click="openDetail(t)">
          <span class="cell-tool">{{ t.tool }}</span>
          <span class="cell-path" :title="t.source_path">{{ t.source_path }}</span>
          <span class="cell-path" :title="t.target_path">{{ t.target_path }}</span>
          <span>{{ formatBytes(t.total_bytes) }}</span>
          <span><Badge :tone="statusTone(t.status)" :label="statusLabel(t.status)" /></span>
          <span class="cell-time">{{ formatTimestamp(t.finished_at ?? t.started_at) }}</span>
          <span class="cell-actions" @click.stop>
            <Button v-if="t.status === TaskStatus.Running" variant="ghost" size="sm" @click="cancelTask(t)">{{ tr("tasks.cancel") }}</Button>
            <Button v-if="t.status === TaskStatus.Failed" variant="ghost" size="sm" @click="retryTask(t)">{{ tr("common.retry") }}</Button>
          </span>
        </div>
      </div>
    </Card>

    <Dialog v-model="detailOpen" :title="`任务详情 - ${selectedTask?.id ?? ''}`" width="640px">
      <template v-if="selectedTask">
        <div class="detail-grid">
          <div class="detail-row"><span>工具</span><span>{{ selectedTask.tool }}</span></div>
          <div class="detail-row"><span>源路径</span><span class="mono">{{ selectedTask.source_path }}</span></div>
          <div class="detail-row"><span>目标路径</span><span class="mono">{{ selectedTask.target_path }}</span></div>
          <div class="detail-row"><span>策略</span><span>{{ selectedTask.method }}</span></div>
          <div class="detail-row"><span>状态</span><span><Badge :tone="statusTone(selectedTask.status)" :label="statusLabel(selectedTask.status)" /></span></div>
          <div class="detail-row"><span>阶段</span><span>{{ selectedTask.state }}</span></div>
          <div class="detail-row"><span>大小</span><span>{{ formatBytes(selectedTask.total_bytes) }}</span></div>
          <div class="detail-row"><span>耗时</span><span>{{ formatDuration(selectedTask.started_at, selectedTask.finished_at) }}</span></div>
          <div v-if="selectedTask.error_message" class="detail-row">
            <span>错误</span><span class="error-text">{{ selectedTask.error_message }}</span>
          </div>
        </div>
        <h4 class="log-title">日志</h4>
        <div class="log-box">
          <div v-for="(log, i) in taskStore.logs" :key="i" class="log-line">
            <span class="log-time">{{ formatTimestamp(log.ts) }}</span>
            <span class="log-level" :class="`log-level--${log.level.toLowerCase()}`">{{ log.level }}</span>
            <span class="log-phase">[{{ log.phase }}]</span>
            <span class="log-msg">{{ log.message }}</span>
          </div>
          <div v-if="taskStore.logs.length === 0" class="empty-hint">无日志</div>
        </div>
      </template>
    </Dialog>

    <Dialog v-model="rollbackOpen" title="回滚管理" width="600px">
      <div v-if="rollbackLoading" class="loading-state">加载中…</div>
      <div v-else-if="snapshots.length === 0" class="empty-hint">暂无可回滚快照</div>
      <div v-else class="snapshot-list">
        <div v-for="s in snapshots" :key="s.id" class="snapshot-item">
          <div class="snapshot-item__info">
            <span class="mono">{{ s.source_path }}</span>
            <Badge :tone="s.status === 'Active' ? 'success' : 'neutral'" :label="s.status" />
            <span class="snapshot-time">{{ formatTimestamp(s.created_at) }}</span>
          </div>
          <Button
            v-if="s.status === 'Active'"
            variant="danger"
            size="sm"
            @click="executeRollback(s.id)"
          >
            回滚
          </Button>
        </div>
      </div>
    </Dialog>
  </div>
</template>

<style scoped>
.tasks-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.tasks-page__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.page-title {
  margin: 0;
  font-size: var(--font-size-2xl);
  color: var(--text-bright);
}
.head-actions {
  display: flex;
  gap: var(--space-2);
}
.filters {
  display: flex;
  gap: var(--space-4);
}
.filter-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.filter-label {
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.filter-input {
  padding: var(--space-2) var(--space-3);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
}
.task-list__head,
.task-list__row {
  display: grid;
  grid-template-columns: 70px 1fr 160px 80px 90px 140px 90px;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  font-size: var(--font-size-sm);
  align-items: center;
}
.task-list__head {
  background: var(--bg-surface-2);
  color: var(--text-secondary);
  font-weight: 600;
  border-radius: var(--radius-sm);
}
.task-list__row {
  border-bottom: 1px solid var(--border-default);
  cursor: pointer;
  transition: background 0.1s;
}
.task-list__row:hover {
  background: var(--bg-hover);
}
.cell-tool {
  font-weight: 600;
  color: var(--text-bright);
}
.cell-path {
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-secondary);
}
.cell-time {
  color: var(--text-muted);
  font-size: var(--font-size-xs);
}
.cell-actions {
  display: flex;
  gap: var(--space-1);
}
.detail-grid {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-bottom: var(--space-4);
}
.detail-row {
  display: flex;
  gap: var(--space-3);
  font-size: var(--font-size-sm);
}
.detail-row > span:first-child {
  width: 80px;
  color: var(--text-secondary);
}
.mono {
  font-family: var(--font-mono);
  word-break: break-all;
}
.error-text {
  color: var(--danger);
}
.log-title {
  margin: 0 0 var(--space-2);
  color: var(--text-bright);
}
.log-box {
  max-height: 240px;
  overflow-y: auto;
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  padding: var(--space-2);
}
.log-line {
  display: flex;
  gap: var(--space-2);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  padding: 1px 0;
}
.log-time {
  color: var(--text-muted);
}
.log-level--error {
  color: var(--danger);
}
.log-level--warn {
  color: var(--warning);
}
.log-level--info {
  color: var(--info);
}
.log-phase {
  color: var(--text-secondary);
}
.log-msg {
  color: var(--text-primary);
  flex: 1;
}
.snapshot-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.snapshot-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
  border-radius: var(--radius-sm);
}
.snapshot-item__info {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex: 1;
  min-width: 0;
}
.snapshot-item__info .mono {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
}
.snapshot-time {
  color: var(--text-muted);
  font-size: var(--font-size-xs);
}
.loading-state,
.empty-hint {
  padding: var(--space-4);
  text-align: center;
  color: var(--text-muted);
}
</style>