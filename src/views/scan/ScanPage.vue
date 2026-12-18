<script setup lang="ts">
import { onMounted, ref, computed } from "vue";
import { useRouter } from "vue-router";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import AlertBar from "@/components/AlertBar.vue";
import ConfirmClearDialog from "@/components/cleanup/ConfirmClearDialog.vue";
import CleanupPreviewDialog from "@/components/cleanup/CleanupPreviewDialog.vue";
import CleanupBatchResult from "@/components/cleanup/CleanupBatchResult.vue";
import { useScanStore } from "@/stores/scan";
import { useToast } from "@/composables/useToast";
import { useCleanup } from "@/composables/useCleanup";
import { useI18n } from "@/i18n";
import { formatBytes } from "@/utils/format";
import { isIncompleteScan, sizeDisplay, isBatchSelectable } from "@/utils/clearPolicy";
import { canDelete, canMigrate, dirActionState, toolsOf, type DirActionState } from "@/utils/componentState";
import { describeError } from "@/types/error";
import {
  type DevEnvironment,
  type ManagedDirectory,
  type CleanupItemReport,
  type CleanupRequest,
  ScanStatus,
  DirType,
} from "@/types";

const router = useRouter();
const store = useScanStore();
const toast = useToast();
const cleanup = useCleanup();
const { t } = useI18n();
const expanded = ref<Set<string>>(new Set());

// R1-08: pending clear target awaiting the Dependency second confirmation.
const confirmTarget = ref<ManagedDirectory | null>(null);

// Batch-2 (T2-06): preview/batch-result dialog state.
const batchPreviewOpen = ref(false);
const batchResultOpen = ref(false);
const batchRunning = ref(false);
const batchReports = ref<CleanupItemReport[]>([]);

onMounted(async () => {
  await store.loadCached();
  if (store.environments.length === 0) await store.run();
});

async function scan() {
  await store.run();
  toast.success(t("scan.scan_done", { n: store.environments.length }));
}

function toggle(tool: string) {
  if (expanded.value.has(tool)) expanded.value.delete(tool);
  else expanded.value.add(tool);
}

function goMigrate(dir: ManagedDirectory, env: DevEnvironment) {
  // AC8: delete and migrate share one component lock — never start a
  // migration while a deletion (or another migration) is in flight.
  if (store.isBusy(dir)) {
    toast.warning(t("scan.operation_in_progress"));
    return;
  }
  router.push({
    path: "/migrate",
    query: { sourcePath: dir.path, tool: env.tool, dirId: dir.id },
  });
}

function onClearClick(dir: ManagedDirectory) {
  if (!canDelete(dir, store.busy)) return;
  // Dependency directories go through the second-confirmation dialog (R1-08).
  if (dir.dir_type === DirType.Dependency) {
    confirmTarget.value = dir;
    return;
  }
  void clearDir(dir, false);
}

async function clearDir(dir: ManagedDirectory, confirm: boolean) {
  if (!confirm && !window.confirm(t("scan.clear_confirm"))) return;
  try {
    const result = await store.clear(dir.path, confirm);
    if (result.status === "empty") {
      toast.info(t("scan.already_empty"));
      return;
    }
    let message = `${t("scan.clear_done")}: ${t("scan.clear_done_files", {
      n: result.removed_files,
      size: formatBytes(result.removed_bytes),
    })}`;
    if (result.status === "partial") {
      // Partial success: report it honestly, never as fully cleared.
      toast.warning(message + ` · ${t("scan.clear_partial")}`);
      return;
    }
    if (result.failed_files > 0) {
      message += ` · ${t("scan.clear_failed_note", { n: result.failed_files })}`;
    }
    toast.success(message);
  } catch (e) {
    // The store recorded a per-path error and kept the old size — surface it.
    toast.error(describeError(e as { code: string; message: string }));
  }
}

// ── batch cleanup (T2-06, D4 final selection rules) ────────────────────

const selectedDirs = computed(() =>
  store.environments
    .flatMap((e) => e.directories)
    .filter((d) => store.isSelected(d.id))
);

function openBatchPreview() {
  if (selectedDirs.value.length === 0) return;
  batchPreviewOpen.value = true;
}

async function runBatchClean() {
  batchRunning.value = true;
  const involved = toolsOf(selectedDirs.value);
  try {
    // Items were confirmed in the preview dialog (dependency warning shown),
    // so confirm=true for every item; the backend still risk-gates each one.
    const requests: CleanupRequest[] = selectedDirs.value.map((d) => ({
      tool: d.tool,
      path: d.path,
      confirm: true,
    }));
    batchReports.value = await cleanup.execute(requests);
    batchPreviewOpen.value = false;
    batchResultOpen.value = true;
    // Per-tool rescans replace the full refresh: exact sizes for exactly the
    // tools that changed, in one pass.
    await store.rescanTools(involved);
  } catch (e) {
    toast.error(describeError(e as { code: string; message: string }));
  } finally {
    batchRunning.value = false;
  }
}

// Only show directories that can be migrated (or were already migrated);
// environments without any such directory are hidden entirely.
const visibleEnvs = computed(() =>
  store.environments
    .map((env) => ({
      ...env,
      directories: env.directories.filter((d) => d.migratable || d.migrated_to),
    }))
    .filter((env) => env.directories.length > 0)
);

const totalSize = computed(() =>
  visibleEnvs.value.reduce(
    (sum, env) => sum + env.directories.reduce((s, d) => s + d.size_bytes, 0),
    0
  )
);

function dirSizeLabel(dir: ManagedDirectory): string {
  if (dirState(dir) === "rescanning") {
    // Never show a stale size while the truth is being re-measured (AC4).
    return t("scan.rescanning");
  }
  return sizeDisplay(dir.scan_status ?? ScanStatus.Completed, dir.size_bytes, formatBytes);
}

function dirState(dir: ManagedDirectory): DirActionState {
  return dirActionState(dir, store.busy);
}

function dirError(dir: ManagedDirectory): string {
  return store.busy.errors.get(dir.path) ?? t("scan.dir_error");
}

function dirStatsIncomplete(dir: ManagedDirectory): boolean {
  return isIncompleteScan(dir.scan_status ?? ScanStatus.Completed);
}

function healthTone(env: DevEnvironment): "success" | "danger" | "neutral" {
  switch (env.health) {
    case "Healthy":
      return "success";
    case "Unhealthy":
      return "danger";
    default:
      return "neutral";
  }
}

function healthLabel(env: DevEnvironment): string {
  switch (env.health) {
    case "Healthy":
      return "健康";
    case "Unhealthy":
      return "异常";
    default:
      return "未知";
  }
}
</script>

<template>
  <div class="scan-page">
    <div class="scan-page__head">
      <h2 class="page-title">{{ t("scan.title") }}</h2>
      <div class="scan-page__actions">
        <Button
          variant="danger"
          :loading="batchRunning"
          :disabled="store.selectedCount === 0"
          @click="openBatchPreview"
        >
          {{ t("cleanup.batch_btn") }} ({{ store.selectedCount }})
        </Button>
        <Button variant="primary" :loading="store.scanning" @click="scan()">
          {{ t("scan.start") }}
        </Button>
      </div>
    </div>

    <AlertBar v-if="store.lastError" tone="danger">{{ store.lastError }}</AlertBar>

    <div class="scan-summary">
      <span>{{ visibleEnvs.length }} {{ t("scan.envs_with_migratable") }}</span>
      <span>{{ t("scan.migratable_space") }} {{ formatBytes(totalSize) }}</span>
    </div>

    <div v-if="store.scanning && store.environments.length === 0" class="loading-state">
      {{ t("scan.scanning") }}
    </div>

    <div v-else class="env-list">
      <Card
        v-for="env in visibleEnvs"
        :key="env.tool"
        :title="env.display_name"
        :subtitle="env.version ? `v${env.version}` : t('scan.not_installed')"
      >
        <template #actions>
          <Badge :tone="healthTone(env)" :label="healthLabel(env)" />
          <Badge v-if="env.installed" tone="accent" :label="t('scan.installed')" />
        </template>
        <div class="env-body">
          <div class="env-meta">
            <span v-if="env.executable_path" class="env-meta__path">
              {{ t("common.path") }}: {{ env.executable_path }}
            </span>
            <span v-if="env.supports_official_config" class="env-meta__flag">
              {{ t("scan.supports_official") }}
            </span>
          </div>
          <div class="dir-list">
            <div
              v-for="dir in env.directories"
              :key="dir.id"
              class="dir-item"
              :class="{ 'dir-item--expanded': expanded.has(dir.id) }"
            >
              <div class="dir-item__head" @click="toggle(dir.id)">
                <!-- D4 final: batch selection — Cache+Completed only. -->
                <input
                  type="checkbox"
                  class="dir-item__select"
                  :checked="store.isSelected(dir.id)"
                  :disabled="!isBatchSelectable(dir)"
                  :title="isBatchSelectable(dir)
                    ? t('cleanup.risk_' + (dir.dir_type === DirType.Cache ? 'safe' : dir.dir_type === DirType.Dependency ? 'dependency' : 'data').toLowerCase() as string)
                    : ''"
                  @click.stop
                  @change="store.toggleSelect(dir.id)"
                />
                <span class="dir-item__type">{{ dir.dir_type }}</span>
                <span class="dir-item__path" :title="dir.path">{{ dir.path }}</span>
                <Badge
                  v-if="dirStatsIncomplete(dir)"
                  tone="warning"
                  :label="t('scan.incomplete_stats')"
                />
                <span class="dir-item__size">{{ dirSizeLabel(dir) }}</span>
                <Badge
                  v-if="dir.migrated_to"
                  tone="success"
                  :label="`${t('scan.migrated_to')} → ${dir.migrated_to}`"
                />
                <Badge
                  v-else-if="dir.migratable"
                  tone="info"
                  :label="t('scan.migratable')"
                />
                <Badge
                  v-else
                  tone="danger"
                  :label="dir.not_migratable_reason || t('scan.dir_missing')"
                />
              </div>
              <div v-if="expanded.has(dir.id)" class="dir-item__actions">
                <!-- Unified action model: button visibility derives from
                     dirActionState — emptied/migrated dirs show NO
                     delete/migrate buttons (AC1/AC2). -->
                <template v-if="dirState(dir) === 'empty'">
                  <Badge tone="success" :label="t('scan.emptied')" />
                </template>
                <template v-else-if="dirState(dir) === 'error'">
                  <Badge tone="danger" :label="dirError(dir)" />
                  <Button variant="ghost" size="sm" @click="store.rescanTool(env.tool)">
                    {{ t("scan.rescan_btn") }}
                  </Button>
                </template>
                <template v-else>
                  <Button
                    v-if="canMigrate(dir, store.busy)"
                    variant="primary"
                    size="sm"
                    @click="goMigrate(dir, env)"
                  >
                    {{ t("scan.migrate_this") }}
                  </Button>
                  <!-- R1-08: visibility mirrors the backend guard policy —
                       Cache clears directly, Dependency via confirm dialog,
                       Data never shows a clear button. -->
                  <Button
                    v-if="canDelete(dir, store.busy)"
                    variant="danger"
                    size="sm"
                    :loading="dirState(dir) === 'deleting'"
                    @click="onClearClick(dir)"
                  >
                    {{ t("scan.clear_btn") }}
                  </Button>
                </template>
                <span v-if="dir.config_key" class="dir-item__config">
                  {{ dir.config_key }}
                </span>
              </div>
            </div>
            <div v-if="env.directories.length === 0" class="empty-hint">
              {{ t("scan.no_dirs") }}
            </div>
          </div>
        </div>
      </Card>
    </div>

    <!-- R1-08: second confirmation for Dependency-type directories (Q5). -->
    <ConfirmClearDialog
      :model-value="confirmTarget !== null"
      :path="confirmTarget?.path ?? ''"
      @update:model-value="(v) => { if (!v) confirmTarget = null; }"
      @confirm="async () => { const d = confirmTarget; confirmTarget = null; if (d) await clearDir(d, true); }"
    />

    <!-- T2-06: batch preview before execution + per-item results after. -->
    <CleanupPreviewDialog
      :model-value="batchPreviewOpen"
      :items="selectedDirs"
      @update:model-value="batchPreviewOpen = $event"
      @confirm="runBatchClean"
    />
    <CleanupBatchResult
      :model-value="batchResultOpen"
      :reports="batchReports"
      @update:model-value="batchResultOpen = $event"
    />
  </div>
</template>

<style scoped>
.scan-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.scan-page__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.page-title {
  margin: 0;
  font-size: var(--font-size-2xl);
  color: var(--text-bright);
}
.scan-page__actions {
  display: flex;
  gap: var(--space-2);
}
.scan-summary {
  display: flex;
  gap: var(--space-5);
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.loading-state {
  padding: var(--space-6);
  text-align: center;
  color: var(--text-secondary);
}
.env-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.env-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.env-meta {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.env-meta__path {
  font-family: var(--font-mono);
}
.env-meta__flag {
  color: var(--success);
}
.dir-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.dir-item {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.dir-item__head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  cursor: pointer;
  transition: background 0.1s;
}
.dir-item__head:hover {
  background: var(--bg-hover);
}
.dir-item__type {
  width: 80px;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.dir-item__path {
  flex: 1;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.dir-item__size {
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
  font-variant-numeric: tabular-nums;
  min-width: 80px;
  text-align: right;
}
.dir-item__actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
}
.dir-item__config {
  font-size: var(--font-size-sm);
  color: var(--text-muted);
  font-family: var(--font-mono);
}
.empty-hint {
  padding: var(--space-3);
  text-align: center;
  color: var(--text-muted);
  font-size: var(--font-size-sm);
}
</style>