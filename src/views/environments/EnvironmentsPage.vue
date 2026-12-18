<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Card from "@/components/Card.vue";
import Badge from "@/components/Badge.vue";
import Button from "@/components/Button.vue";
import { useEnv } from "@/composables/useEnv";
import { useToolSpecs, type ToolSpecInfo } from "@/composables/useToolSpecs";
import { useScanStore } from "@/stores/scan";
import { useToast } from "@/composables/useToast";
import { useI18n } from "@/i18n";
import { formatBytes } from "@/utils/format";
import type { DevEnvironment, ManagedDirectory } from "@/types";

const envApi = useEnv();
const specsApi = useToolSpecs();
const scanStore = useScanStore();
const toast = useToast();
const { t } = useI18n();

const allEnvironments = ref<DevEnvironment[]>([]);
const specsByTool = ref<Record<string, ToolSpecInfo | null>>({});
const loading = ref(false);
const selectedTool = ref<string | null>(null);
const detail = ref<DevEnvironment | null>(null);

onMounted(async () => {
  loading.value = true;
  try {
    // Installed tools, plus tools that own managed dirs or cleanup policies
    // (pure-cleanup components like %TEMP% have neither an exe nor dirs).
    const all = await envApi.list();
    allEnvironments.value = all;
    // Load the JSON-driven component specs for the detail panel.
    try {
      const specs = await specsApi.get();
      const map: Record<string, ToolSpecInfo | null> = {};
      for (const s of specs.tools) map[s.tool] = s;
      specsByTool.value = map;
    } catch {
      /* specs are optional decoration */
    }
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    loading.value = false;
  }
});

async function showDetail(env: DevEnvironment) {
  selectedTool.value = env.tool;
  detail.value = env;
}

function specFor(env: DevEnvironment): ToolSpecInfo | null {
  return specsByTool.value[env.tool] ?? null;
}

function hasCleanups(tool: string): boolean {
  return (specsByTool.value[tool]?.cleanups?.length ?? 0) > 0;
}

const environments = computed(() =>
  allEnvironments.value.filter(
    (e) => e.installed || e.directories.length > 0 || hasCleanups(e.tool)
  )
);

function cleanupText(env: DevEnvironment): string {
  const cs = specFor(env)?.cleanups ?? [];
  if (cs.length === 0) return t("common.none");
  const parts = cs.map((c) => {
    const base = c.strategy === "shell" ? "shell" : c.strategy;
    return c.max_age_days ? `${base}·${c.max_age_days}d` : base;
  });
  return parts.join(" + ");
}

const cleanupRunning = ref<string | null>(null);

async function runCleanup(env: DevEnvironment) {
  const spec = specFor(env);
  if (!spec || (spec.cleanups?.length ?? 0) === 0) return;
  if (!confirm(t("env.cleanup_confirm"))) return;
  cleanupRunning.value = env.tool;
  try {
    const summary = await envApi.cleanup(env.tool);
    toast.success(`${t("env.cleanup_done")}: ${summary}`);
    // State sync: the backend dropped the stale scan_cache rows for every
    // cleaned path — re-measure this component so sizes reflect the disk.
    await scanStore.rescanTool(env.tool);
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    cleanupRunning.value = null;
  }
}

async function restore(dir: ManagedDirectory) {
  try {
    await envApi.restore(dir.id);
    toast.success(`${t("common.restore")}: ${dir.path}`);
    if (selectedTool.value) {
      const env = environments.value.find((e) => e.tool === selectedTool.value);
      if (env) await showDetail(env);
    }
  } catch (e) {
    toast.error((e as Error).message);
  }
}
</script>

<template>
  <div class="env-page">
    <h2 class="page-title">{{ t("env.title") }}</h2>

    <div v-if="loading" class="loading-state">{{ t("common.loading") }}</div>

    <div v-else class="env-layout">
      <div class="env-sidebar">
        <div
          v-for="env in environments"
          :key="env.tool"
          class="env-entry"
          :class="{ active: selectedTool === env.tool }"
          @click="showDetail(env)"
        >
          <span class="env-entry__name">{{ env.display_name }}</span>
        </div>
        <div v-if="environments.length === 0" class="empty-hint">{{ t("env.empty") }}</div>
      </div>

      <div class="env-detail">
        <Card v-if="detail" :title="detail.display_name" :subtitle="detail.version ? `v${detail.version}` : t('env.no_versions')">
          <div class="detail-body">
            <div class="detail-meta">
              <div class="meta-row">
                <span class="meta-label">{{ t("env.install_dir") }}</span>
                <span class="meta-value">{{ detail.executable_path || t("common.none") }}</span>
              </div>
              <div class="meta-row">
                <span class="meta-label">{{ t("env.install_status") }}</span>
                <Badge :tone="detail.installed ? 'success' : 'neutral'" :label="detail.installed ? t('env.installed') : t('env.not_installed')" />
              </div>
              <div class="meta-row">
                <span class="meta-label">{{ t("env.official_config") }}</span>
                <Badge :tone="detail.supports_official_config ? 'success' : 'neutral'" :label="detail.supports_official_config ? t('env.supported') : t('env.unsupported')" />
              </div>
            </div>

            <h4 class="sub-title">{{ t("env.managed_dirs") }}</h4>
            <div class="dir-table">
              <div class="dir-table__head">
                <span>{{ t("common.type") }}</span>
                <span>{{ t("common.path") }}</span>
                <span>{{ t("common.size") }}</span>
                <span>{{ t("common.status") }}</span>
                <span>{{ t("common.actions") }}</span>
              </div>
              <div v-for="dir in detail.directories" :key="dir.id" class="dir-table__row">
                <span>{{ dir.dir_type }}</span>
                <span class="mono" :title="dir.path">{{ dir.path }}</span>
                <span>{{ formatBytes(dir.size_bytes) }}</span>
                <span>
                  <Badge v-if="dir.migrated_to" tone="success" :label="dir.migrated_to" />
                  <Badge v-else tone="neutral" :label="t('scan.at_origin')" />
                </span>
                <span>
                  <Button v-if="dir.migrated_to" variant="ghost" size="sm" @click="restore(dir)">
                    {{ t("common.restore") }}
                  </Button>
                </span>
              </div>
              <div v-if="detail.directories.length === 0" class="empty-hint">
                {{ t("env.no_dirs") }}
              </div>
            </div>

            <template v-if="specFor(detail)">
              <h4 class="sub-title">{{ t("env.component_config") }}</h4>
              <div v-if="(specFor(detail)!.cleanups?.length ?? 0) > 0" class="cleanup-row">
                <Button
                  variant="secondary"
                  size="sm"
                  :loading="cleanupRunning === detail.tool"
                  @click="runCleanup(detail)"
                >
                  {{ t("env.cleanup_btn") }}
                </Button>
              </div>
              <div class="spec-grid">
                <div class="spec-row"><span class="spec-label">{{ t("env.os") }}</span><span>{{ specFor(detail)!.os }}</span></div>
                <div class="spec-row"><span class="spec-label">{{ t("env.verify_cmd") }}</span><span class="mono">{{ specFor(detail)!.verify_shell || t("common.none") }}</span></div>
                <div class="spec-row"><span class="spec-label">{{ t("env.verify_expect") }}</span><span class="mono">{{ specFor(detail)!.verify_expect_contains || t("common.none") }}</span></div>
                <div class="spec-row"><span class="spec-label">{{ t("env.env_shell") }}</span><span class="mono">{{ specFor(detail)!.env_setup_shell || t("common.none") }}</span></div>
                <div class="spec-row"><span class="spec-label">{{ t("env.cleanup_policy") }}</span><span>{{ cleanupText(detail) }}</span></div>
                <div class="spec-row"><span class="spec-label">{{ t("env.cleanup_cmd") }}</span><span class="mono">{{ specFor(detail)!.cleanups.find((c) => c.shell)?.shell || t("common.none") }}</span></div>
              </div>
              <div v-if="specFor(detail)!.dirs.length > 0" class="spec-dirs">
                <div class="spec-dirs__head">
                  <span>{{ t("common.type") }}</span>
                  <span>{{ t("common.path") }}</span>
                  <span>{{ t("env.env_shell") }}</span>
                  <span>{{ t("env.verify_expect") }}</span>
                </div>
                <div v-for="(d, i) in specFor(detail)!.dirs" :key="i" class="spec-dirs__row">
                  <span>{{ d.dir_type }}</span>
                  <span class="mono" :title="d.path">{{ d.path }}</span>
                  <span class="mono">{{ d.env_override || t("common.none") }}</span>
                  <span class="mono">{{ d.config_key || t("common.none") }}</span>
                </div>
              </div>
            </template>
          </div>
        </Card>
        <div v-else class="empty-detail">
          <p>{{ t("env.select_hint") }}</p>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.env-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.page-title {
  margin: 0;
  font-size: var(--font-size-2xl);
  color: var(--text-bright);
}
.loading-state {
  padding: var(--space-6);
  text-align: center;
  color: var(--text-secondary);
}
.env-layout {
  display: flex;
  gap: var(--space-4);
  min-height: 400px;
}
.env-sidebar {
  width: 240px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  padding: var(--space-2);
}
.env-entry {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  cursor: pointer;
  transition: background 0.1s;
}
.env-entry:hover {
  background: var(--bg-hover);
}
.env-entry.active {
  background: var(--bg-active);
}
.env-entry__name {
  color: var(--text-primary);
  font-size: var(--font-size-base);
}
.env-detail {
  flex: 1;
  min-width: 0;
}
.detail-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.detail-meta {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.meta-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.meta-label {
  width: 130px;
  flex-shrink: 0;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
.meta-value {
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  word-break: break-all;
}
.sub-title {
  margin: 0;
  font-size: var(--font-size-base);
  color: var(--text-bright);
  font-weight: 600;
}
.cleanup-row {
  display: flex;
}
.dir-table {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.dir-table__head,
.dir-table__row {
  display: grid;
  grid-template-columns: 80px 1fr 90px 140px 80px;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  font-size: var(--font-size-sm);
}
.dir-table__head {
  background: var(--bg-surface-2);
  color: var(--text-secondary);
  font-weight: 600;
}
.dir-table__row {
  border-top: 1px solid var(--border-default);
  align-items: center;
}
.spec-grid {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.spec-row {
  display: flex;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  font-size: var(--font-size-sm);
  border-bottom: 1px solid var(--border-default);
}
.spec-row:last-child {
  border-bottom: none;
}
.spec-label {
  width: 150px;
  flex-shrink: 0;
  color: var(--text-secondary);
}
.spec-dirs {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  overflow: hidden;
}
.spec-dirs__head,
.spec-dirs__row {
  display: grid;
  grid-template-columns: 90px 1fr 150px 140px;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  font-size: var(--font-size-sm);
}
.spec-dirs__head {
  background: var(--bg-surface-2);
  color: var(--text-secondary);
  font-weight: 600;
}
.spec-dirs__row {
  border-top: 1px solid var(--border-default);
}
.mono {
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.empty-hint {
  padding: var(--space-3);
  text-align: center;
  color: var(--text-muted);
  font-size: var(--font-size-sm);
}
.empty-detail {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 200px;
  color: var(--text-muted);
}
</style>