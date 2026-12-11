<script setup lang="ts">
import { onMounted, computed } from "vue";
import { useRouter } from "vue-router";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import AlertBar from "@/components/AlertBar.vue";
import ProgressBar from "@/components/ProgressBar.vue";
import { useDashboardStore } from "@/stores/dashboard";
import { useI18n } from "@/i18n";
import { formatBytes, formatTimestamp } from "@/utils/format";
import { TaskStatus, type DiskInfo } from "@/types";

const { t } = useI18n();
const router = useRouter();
const store = useDashboardStore();

onMounted(() => store.load());

const maxUsage = computed(() => {
  if (!store.overview) return 1;
  return Math.max(1, ...store.overview.env_usage.map((u) => u.size_bytes));
});

function diskUsagePct(d: DiskInfo): number {
  if (d.total_bytes <= 0) return 0;
  return Math.round(((d.total_bytes - d.free_bytes) / d.total_bytes) * 100);
}

function taskStatusTone(status: TaskStatus): "neutral" | "success" | "warning" | "danger" | "info" {
  switch (status) {
    case TaskStatus.Completed:
      return "success";
    case TaskStatus.Failed:
      return "danger";
    case TaskStatus.Running:
      return "info";
    case TaskStatus.Cancelled:
    case TaskStatus.Interrupted:
      return "warning";
    case TaskStatus.RolledBack:
      return "neutral";
    default:
      return "neutral";
  }
}

function taskStatusLabel(status: TaskStatus): string {
  const map: Record<TaskStatus, string> = {
    [TaskStatus.Pending]: t("tasks.st_pending"),
    [TaskStatus.Running]: t("tasks.st_running"),
    [TaskStatus.Completed]: t("tasks.st_completed"),
    [TaskStatus.Failed]: t("tasks.st_failed"),
    [TaskStatus.Cancelled]: t("tasks.st_cancelled"),
    [TaskStatus.Interrupted]: t("tasks.st_interrupted"),
    [TaskStatus.RolledBack]: t("tasks.st_rolled_back"),
  };
  return map[status] ?? status;
}

function goScan() {
  router.push("/scan");
}
</script>

<template>
  <div class="dashboard">
    <div class="dashboard__head">
      <h2 class="page-title">{{ t("dash.title") }}</h2>
      <Button variant="secondary" @click="store.load()">{{ t("common.refresh") }}</Button>
    </div>

    <div v-if="store.loading && !store.overview" class="loading-state">{{ t("common.loading") }}</div>
    <div v-else-if="store.lastError" class="error-state">
      <AlertBar tone="danger" :title="t('dash.load_failed')">{{ store.lastError }}</AlertBar>
    </div>

    <template v-else-if="store.overview">
      <!-- Alerts -->
      <AlertBar
        v-for="(alert, i) in store.overview.alerts"
        :key="i"
        tone="warning"
        dismissible
        class="dashboard__alert"
      >
        {{ alert }}
      </AlertBar>

      <!-- Disks -->
      <div class="section">
        <h3 class="section-title">{{ t("dash.disks") }}</h3>
        <div class="disk-cards">
          <Card v-for="d in store.overview.disks" :key="d.drive_letter" class="disk-card">
            <div class="disk-card__head">
              <span class="disk-card__letter">{{ d.drive_letter }}</span>
              <Badge v-if="d.is_system" tone="warning" :label="t('dash.system')" />
              <Badge v-if="d.unavailable" tone="danger" :label="t('dash.unavailable')" />
            </div>
            <ProgressBar
              :value="d.total_bytes - d.free_bytes"
              :max="d.total_bytes"
              :label="`${t('dash.used')} ${diskUsagePct(d)}%`"
              :status="diskUsagePct(d) > 85 ? 'danger' : 'default'"
            />
            <div class="disk-card__stats">
              <span>{{ formatBytes(d.free_bytes) }}</span>
              <span>{{ formatBytes(d.total_bytes) }}</span>
            </div>
          </Card>
        </div>
      </div>

      <!-- Environment usage -->
      <div class="section">
        <h3 class="section-title">{{ t("dash.env_usage") }}</h3>
        <Card>
          <div class="usage-chart">
            <div v-for="u in store.overview.env_usage" :key="u.tool" class="usage-row">
              <span class="usage-row__label">{{ u.tool }}</span>
              <div class="usage-row__bar">
                <div
                  class="usage-row__fill"
                  :style="{ width: `${(u.size_bytes / maxUsage) * 100}%` }"
                />
              </div>
              <span class="usage-row__value">{{ formatBytes(u.size_bytes) }}</span>
            </div>
            <div v-if="store.overview.env_usage.length === 0" class="empty-hint">
              {{ t("dash.no_data") }}
            </div>
          </div>
        </Card>
      </div>

      <!-- Releasable -->
      <div class="section">
        <Card elevation class="release-card">
          <div class="release-card__info">
            <span class="release-card__label">{{ t("dash.releasable") }}</span>
            <span class="release-card__value">{{ formatBytes(store.overview.releasable_bytes) }}</span>
            <span class="release-card__freed">
              {{ t("dash.freed_total") }}: {{ formatBytes(store.overview.freed_bytes_total) }}
            </span>
          </div>
          <Button variant="primary" @click="goScan">{{ t("dash.go_scan") }}</Button>
        </Card>
      </div>

      <!-- Recent tasks -->
      <div class="section">
        <h3 class="section-title">{{ t("dash.recent_tasks") }}</h3>
        <Card>
          <div v-if="store.overview.recent_tasks.length > 0" class="recent-tasks">
            <div
              v-for="t in store.overview.recent_tasks"
              :key="t.id"
              class="recent-task"
              @click="router.push('/tasks')"
            >
              <span class="recent-task__tool">{{ t.tool }}</span>
              <span class="recent-task__path" :title="t.source_path">{{ t.source_path }}</span>
              <Badge :tone="taskStatusTone(t.status)" :label="taskStatusLabel(t.status)" />
              <span class="recent-task__time">{{ formatTimestamp(t.finished_at ?? t.started_at) }}</span>
            </div>
          </div>
          <div v-else class="empty-hint">{{ t("dash.no_tasks") }}</div>
        </Card>
      </div>
    </template>
  </div>
</template>

<style scoped>
.dashboard {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.dashboard__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.page-title {
  margin: 0;
  font-size: var(--font-size-2xl);
  color: var(--text-bright);
}
.loading-state,
.error-state {
  padding: var(--space-6);
  text-align: center;
  color: var(--text-secondary);
}
.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.section-title {
  margin: 0;
  font-size: var(--font-size-lg);
  color: var(--text-primary);
  font-weight: 600;
}
.disk-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: var(--space-3);
}
.disk-card__head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
}
.disk-card__letter {
  font-size: var(--font-size-xl);
  font-weight: 700;
  color: var(--text-bright);
}
.disk-card__stats {
  display: flex;
  justify-content: space-between;
  margin-top: var(--space-2);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.usage-chart {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.usage-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.usage-row__label {
  width: 80px;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.usage-row__bar {
  flex: 1;
  height: 18px;
  background: var(--bg-surface-2);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.usage-row__fill {
  height: 100%;
  background: var(--accent);
  border-radius: var(--radius-sm);
  transition: width 0.3s;
}
.usage-row__value {
  width: 90px;
  text-align: right;
  color: var(--text-primary);
  font-size: var(--font-size-sm);
  font-variant-numeric: tabular-nums;
}
.release-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.release-card__info {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.release-card__label {
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.release-card__value {
  font-size: var(--font-size-2xl);
  font-weight: 700;
  color: var(--success);
}
.recent-tasks {
  display: flex;
  flex-direction: column;
}
.recent-task {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  cursor: pointer;
  transition: background 0.1s;
}
.recent-task:hover {
  background: var(--bg-hover);
}
.recent-task__tool {
  font-weight: 600;
  color: var(--text-bright);
  min-width: 70px;
}
.recent-task__path {
  flex: 1;
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.recent-task__time {
  color: var(--text-muted);
  font-size: var(--font-size-xs);
}
.empty-hint {
  padding: var(--space-4);
  text-align: center;
  color: var(--text-muted);
}
</style>