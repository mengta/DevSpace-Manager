<script setup lang="ts">
import { computed } from "vue";
import Dialog from "@/components/Dialog.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import { useI18n } from "@/i18n";
import { formatBytes } from "@/utils/format";
import { isBatchSelectable } from "@/utils/clearPolicy";
import { DirType, type ManagedDirectory } from "@/types";

/**
 * Batch-2 cleanup preview dialog (T2-06): shows the selected items with
 * risk badges and totals before executing. Dependency items display the
 * strong-confirm text (Q5); Data items never reach this dialog.
 */
const props = defineProps<{
  modelValue: boolean;
  items: ManagedDirectory[];
}>();

const emit = defineEmits<{
  "update:modelValue": [boolean];
  confirm: [];
}>();

const { t } = useI18n();

const selectable = computed(() => props.items.filter(isBatchSelectable));

const dependencyCount = computed(
  () => selectable.value.filter((d) => d.dir_type === DirType.Dependency).length
);

const totalBytes = computed(() =>
  selectable.value.reduce((sum, d) => sum + d.size_bytes, 0)
);

function riskTone(dir: ManagedDirectory): "success" | "warning" | "danger" {
  switch (dir.dir_type) {
    case DirType.Cache:
      return "success";
    case DirType.Dependency:
      return "warning";
    default:
      return "danger";
  }
}

function riskLabel(dir: ManagedDirectory): string {
  switch (dir.dir_type) {
    case DirType.Cache:
      return t("cleanup.risk_safe");
    case DirType.Dependency:
      return t("cleanup.risk_dependency");
    default:
      return t("cleanup.risk_data");
  }
}

function cancel() {
  emit("update:modelValue", false);
}

function doConfirm() {
  emit("update:modelValue", false);
  emit("confirm");
}
</script>

<template>
  <Dialog
    :model-value="props.modelValue"
    :title="t('cleanup.batch_title')"
    width="560px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="batch-summary">
      {{
        t("cleanup.batch_summary", { n: selectable.length, size: formatBytes(totalBytes) })
      }}
    </p>

    <ul class="batch-items">
      <li v-for="d in selectable" :key="d.id" class="batch-item">
        <Badge :tone="riskTone(d)" :label="riskLabel(d)" />
        <span class="batch-item__path" :title="d.path">{{ d.path }}</span>
        <span class="batch-item__size">{{ formatBytes(d.size_bytes) }}</span>
      </li>
    </ul>

    <p v-if="dependencyCount > 0" class="batch-warning">
      {{ t("cleanup.dependency_warning", { n: dependencyCount }) }}
    </p>

    <template #footer>
      <Button variant="ghost" @click="cancel">{{ t("common.cancel") }}</Button>
      <Button variant="danger" @click="doConfirm">
        {{ t("cleanup.batch_confirm", { n: selectable.length }) }}
      </Button>
    </template>
  </Dialog>
</template>

<style scoped>
.batch-summary {
  margin: 0 0 var(--space-3);
  color: var(--text-primary);
}
.batch-items {
  list-style: none;
  margin: 0 0 var(--space-3);
  padding: 0;
  max-height: 240px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.batch-item {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
}
.batch-item__path {
  flex: 1;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.batch-item__size {
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
  font-variant-numeric: tabular-nums;
}
.batch-warning {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
  border-left: 3px solid var(--warning);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
  font-size: var(--font-size-sm);
}
</style>