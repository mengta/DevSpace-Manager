<script setup lang="ts">
import { onMounted, ref, computed } from "vue";
import { useRouter } from "vue-router";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import AlertBar from "@/components/AlertBar.vue";
import { useScanStore } from "@/stores/scan";
import { useToast } from "@/composables/useToast";
import { useI18n } from "@/i18n";
import { formatBytes } from "@/utils/format";
import { type DevEnvironment, type ManagedDirectory } from "@/types";

const router = useRouter();
const store = useScanStore();
const toast = useToast();
const { t } = useI18n();
const expanded = ref<Set<string>>(new Set());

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
  router.push({
    path: "/migrate",
    query: { sourcePath: dir.path, tool: env.tool, dirId: dir.id },
  });
}

async function clearDir(dir: ManagedDirectory) {
  if (!confirm(t("scan.clear_confirm"))) return;
  try {
    const summary = await store.clear(dir.path);
    toast.success(`${t("scan.clear_done")}: ${summary}`);
    // Sizes changed — refresh the scan cache right away (fast scan).
    await store.refresh();
  } catch (e) {
    toast.error((e as Error).message);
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
                <span class="dir-item__type">{{ dir.dir_type }}</span>
                <span class="dir-item__path" :title="dir.path">{{ dir.path }}</span>
                <span class="dir-item__size">{{ formatBytes(dir.size_bytes) }}</span>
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
                <Button
                  v-if="dir.migratable && !dir.migrated_to"
                  variant="primary"
                  size="sm"
                  @click="goMigrate(dir, env)"
                >
                  {{ t("scan.migrate_this") }}
                </Button>
                <Button
                  v-if="dir.migratable && !dir.migrated_to"
                  variant="danger"
                  size="sm"
                  @click="clearDir(dir)"
                >
                  {{ t("scan.clear_btn") }}
                </Button>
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