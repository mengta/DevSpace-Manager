<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Card from "@/components/Card.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import AlertBar from "@/components/AlertBar.vue";
import JsonTree from "@/components/JsonTree.vue";
import { useSettingsStore } from "@/stores/settings";
import { useToast } from "@/composables/useToast";
import { useToolSpecs } from "@/composables/useToolSpecs";
import { useI18n } from "@/i18n";
import {
  MigrationMethod,
  VerifyLevel,
  LogLevel,
  type DiskStrategy,
} from "@/types";

const store = useSettingsStore();
const toast = useToast();
const { t, locale, setLocale } = useI18n();
const saving = ref(false);
const newProtectedPath = ref("");

onMounted(() => store.load());

const draft = ref<DiskStrategy | null>(null);

function startEdit() {
  if (store.strategy) draft.value = { ...store.strategy, excluded_paths: [...store.strategy.excluded_paths], protected_paths: [...store.strategy.protected_paths] };
}

async function save() {
  if (!draft.value) return;
  saving.value = true;
  try {
    await store.save(draft.value);
    toast.success(t("set.spec_saved"));
    draft.value = null;
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    saving.value = false;
  }
}

function cancelEdit() {
  draft.value = null;
}

async function addProtected() {
  if (!newProtectedPath.value) return;
  try {
    await store.addProtectedPath(newProtectedPath.value);
    newProtectedPath.value = "";
  } catch (e) {
    toast.error((e as Error).message);
  }
}

async function removeProtected(path: string) {
  try {
    await store.removeProtectedPath(path);
  } catch (e) {
    toast.error((e as Error).message);
  }
}

const isEditing = ref(false);

// ── Tool specs (JSON-driven component config) ──
const specsApi = useToolSpecs();
const specsJson = ref("");
const specsLoading = ref(false);
const specsImporting = ref(false);
const viewMode = ref<"tree" | "edit">("tree");

const parsedSpecs = computed(() => {
  try {
    return JSON.parse(specsJson.value);
  } catch {
    return { error: "JSON parse failed — switch to edit mode to fix" };
  }
});

async function loadSpecs() {
  specsLoading.value = true;
  try {
    const specs = await specsApi.get();
    specsJson.value = JSON.stringify(specs, null, 2);
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    specsLoading.value = false;
  }
}

async function importSpecs() {
  if (!specsJson.value.trim()) return;
  specsImporting.value = true;
  try {
    await specsApi.importJson(specsJson.value);
    toast.success(t("set.spec_saved"));
  } catch (e) {
    toast.error((e as Error).message);
  } finally {
    specsImporting.value = false;
  }
}

onMounted(() => loadSpecs());
</script>

<template>
  <div class="settings-page">
    <h2 class="page-title">{{ t("set.title") }}</h2>

    <div v-if="store.loading" class="loading-state">{{ t("common.loading") }}</div>

    <template v-else-if="store.strategy">
      <Card :title="t('common.language')">
        <div class="lang-switch">
          <button
            class="lang-btn"
            :class="{ active: locale === 'zh' }"
            @click="setLocale('zh')"
          >
            中文
          </button>
          <button
            class="lang-btn"
            :class="{ active: locale === 'en' }"
            @click="setLocale('en')"
          >
            English
          </button>
        </div>
      </Card>

      <Card :title="t('set.strategy')">
        <template #actions>
          <template v-if="isEditing">
            <Button variant="ghost" size="sm" @click="isEditing = false; cancelEdit()">{{ t("common.cancel") }}</Button>
            <Button variant="primary" size="sm" :loading="saving" @click="save">{{ t("common.save") }}</Button>
          </template>
          <Button v-else variant="secondary" size="sm" @click="isEditing = true; startEdit()">{{ t("set.edit") }}</Button>
        </template>
        <div v-if="isEditing && draft" class="form">
          <label class="form-row">
            <span class="form-label">{{ t("set.default_drive") }}</span>
            <input v-model="draft.default_target_drive" class="form-input" :placeholder="t('set.drive_placeholder')" />
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.default_method") }}</span>
            <select v-model="draft.default_method" class="form-input">
              <option :value="MigrationMethod.OfficialConfig">{{ t("migrate.method_official") }}</option>
              <option :value="MigrationMethod.Junction">{{ t("migrate.method_junction") }}</option>
              <option :value="MigrationMethod.Symlink">{{ t("migrate.method_symlink") }}</option>
              <option :value="MigrationMethod.FileCopy">{{ t("migrate.method_copy") }}</option>
            </select>
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.default_verify") }}</span>
            <select v-model="draft.default_verify_level" class="form-input">
              <option :value="VerifyLevel.Quick">{{ t("migrate.verify_quick") }}</option>
              <option :value="VerifyLevel.Strict">{{ t("migrate.verify_strict") }}</option>
            </select>
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.alert_threshold") }}</span>
            <input v-model.number="draft.alert_threshold_percent" type="number" min="1" max="100" class="form-input" />
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.snapshot_retention") }}</span>
            <input v-model.number="draft.snapshot_retention" type="number" min="0" class="form-input" />
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.log_level") }}</span>
            <select v-model="draft.log_level" class="form-input">
              <option :value="LogLevel.Debug">Debug</option>
              <option :value="LogLevel.Info">Info</option>
              <option :value="LogLevel.Warn">Warn</option>
              <option :value="LogLevel.Error">Error</option>
            </select>
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.log_retention") }}</span>
            <input v-model.number="draft.log_retention_days" type="number" min="1" class="form-input" />
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.dashboard_refresh") }}</span>
            <input v-model.number="draft.dashboard_refresh_seconds" type="number" min="5" class="form-input" />
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.scan_timeout") }}</span>
            <input v-model.number="draft.scan_timeout_seconds" type="number" min="10" class="form-input" />
          </label>
          <label class="form-row">
            <span class="form-label">
              <input v-model="draft.snapshot_enabled" type="checkbox" />
              {{ t("set.snapshot_enabled") }}
            </span>
          </label>
          <label class="form-row">
            <span class="form-label">{{ t("set.excluded") }}</span>
            <textarea
              :value="draft.excluded_paths.join('\n')"
              @input="draft.excluded_paths = ($event.target as HTMLTextAreaElement).value.split('\n').filter(Boolean)"
              class="form-input form-textarea"
              rows="3"
            />
          </label>
        </div>
        <div v-else class="readonly-grid">
          <div class="ro-row"><span>{{ t("set.default_drive") }}</span><span>{{ store.strategy.default_target_drive || t("set.not_set") }}</span></div>
          <div class="ro-row"><span>{{ t("set.default_method") }}</span><span>{{ store.strategy.default_method }}</span></div>
          <div class="ro-row"><span>{{ t("set.default_verify") }}</span><span>{{ store.strategy.default_verify_level }}</span></div>
          <div class="ro-row"><span>{{ t("set.alert_threshold") }}</span><span>{{ store.strategy.alert_threshold_percent }}%</span></div>
          <div class="ro-row"><span>{{ t("set.snapshot_count") }}</span><span>{{ store.strategy.snapshot_retention }} {{ t("set.snapshot_retention_unit") }}</span></div>
          <div class="ro-row"><span>{{ t("set.log_level") }}</span><span>{{ store.strategy.log_level }}</span></div>
          <div class="ro-row"><span>{{ t("set.log_days") }}</span><span>{{ store.strategy.log_retention_days }} {{ t("set.log_retention_unit") }}</span></div>
          <div class="ro-row"><span>{{ t("set.snapshot_enabled") }}</span><Badge :tone="store.strategy.snapshot_enabled ? 'success' : 'neutral'" :label="store.strategy.snapshot_enabled ? t('set.enabled') : t('set.disabled')" /></div>
        </div>
      </Card>

      <Card :title="t('set.protected')">
        <AlertBar tone="info" dismissible>{{ t("set.protected_hint") }}</AlertBar>
        <div class="protected-list">
          <div v-for="p in store.protectedPaths" :key="p" class="protected-item">
            <span class="mono">{{ p }}</span>
            <Button variant="ghost" size="sm" @click="removeProtected(p)">{{ t("set.remove") }}</Button>
          </div>
          <div v-if="store.protectedPaths.length === 0" class="empty-hint">{{ t("set.no_protected") }}</div>
        </div>
        <div class="protected-add">
          <input v-model="newProtectedPath" class="form-input" :placeholder="t('set.protected_placeholder')" />
          <Button variant="secondary" @click="addProtected">{{ t("set.add") }}</Button>
        </div>
      </Card>

      <Card :title="t('set.component_config')">
        <template #actions>
          <Button
            variant="ghost"
            size="sm"
            @click="viewMode = viewMode === 'tree' ? 'edit' : 'tree'"
          >
            {{ viewMode === "tree" ? t("set.edit_mode") : t("set.tree_view") }}
          </Button>
          <Button variant="ghost" size="sm" :loading="specsLoading" @click="loadSpecs">
            {{ t("common.refresh") }}
          </Button>
          <Button
            v-if="viewMode === 'edit'"
            variant="primary"
            size="sm"
            :loading="specsImporting"
            @click="importSpecs"
          >
            {{ t("set.save_apply") }}
          </Button>
        </template>
        <div v-if="viewMode === 'tree'" class="specs-tree">
          <JsonTree :value="parsedSpecs" :depth="0" />
        </div>
        <textarea
          v-else
          v-model="specsJson"
          class="form-input form-textarea specs-textarea"
          rows="24"
          spellcheck="false"
        />
      </Card>
    </template>
  </div>
</template>

<style scoped>
.settings-page {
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
.lang-switch {
  display: flex;
  gap: var(--space-2);
}
.lang-btn {
  padding: var(--space-2) var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  background: var(--bg-surface-2);
  color: var(--text-secondary);
  cursor: pointer;
  transition: all 0.12s;
}
.lang-btn:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.lang-btn.active {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--text-bright);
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
  font-family: inherit;
}
.form-input:focus {
  outline: none;
  border-color: var(--border-focus);
}
.form-textarea {
  resize: vertical;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}
.readonly-grid {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.ro-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--border-default);
  font-size: var(--font-size-base);
}
.ro-row > span:first-child {
  color: var(--text-secondary);
}
.ro-row > span:last-child {
  color: var(--text-primary);
}
.protected-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  margin: var(--space-3) 0;
}
.protected-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
  border-radius: var(--radius-sm);
}
.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
  word-break: break-all;
}
.protected-add {
  display: flex;
  gap: var(--space-2);
}
.protected-add .form-input {
  flex: 1;
}
.empty-hint {
  padding: var(--space-3);
  text-align: center;
  color: var(--text-muted);
  font-size: var(--font-size-sm);
}
.specs-tree {
  margin-top: var(--space-3);
  padding: var(--space-3);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  max-height: 560px;
  overflow: auto;
}
.specs-textarea {
  margin-top: var(--space-3);
  min-height: 560px;
  resize: vertical;
}
</style>