<script setup lang="ts">
import Dialog from "@/components/Dialog.vue";
import Button from "@/components/Button.vue";
import Badge from "@/components/Badge.vue";
import { useI18n } from "@/i18n";
import { formatBytes } from "@/utils/format";
import { CleanupItemStatus, type CleanupItemReport } from "@/types";

/**
 * Batch-2 result list (T2-06, R2-03/R2-08): one row per item with
 * success/failure/skip status, per-item numbers and the skip reason.
 */
const props = defineProps<{
  modelValue: boolean;
  reports: CleanupItemReport[];
}>();

const emit = defineEmits<{ "update:modelValue": [boolean] }>();

const { t } = useI18n();

function statusTone(status: CleanupItemStatus): "success" | "danger" | "neutral" {
  switch (status) {
    case CleanupItemStatus.Success:
      return "success";
    case CleanupItemStatus.Failed:
      return "danger";
    default:
      return "neutral";
  }
}

function statusLabel(status: CleanupItemStatus): string {
  switch (status) {
    case CleanupItemStatus.Success:
      return t("cleanup.item_success");
    case CleanupItemStatus.Failed:
      return t("cleanup.item_failed");
    default:
      return t("cleanup.item_skipped");
  }
}

function itemDetail(r: CleanupItemReport): string {
  if (r.report) {
    let line = t("cleanup.item_detail", {
      files: r.report.removed_files,
      size: formatBytes(r.report.removed_bytes),
    });
    if (r.report.failed_files > 0) {
      line += ` · ${t("cleanup.item_failed_files", { n: r.report.failed_files })}`;
    }
    if (r.report.external_interference) {
      line += ` · ${t("cleanup.item_interference")}`;
    }
    if (r.report.measured_before_bytes == null && r.strategy.startsWith("shell:")) {
      line += ` · ${t("cleanup.item_unmeasurable")}`;
    }
    return line;
  }
  return r.skip_reason ?? "";
}

function close() {
  emit("update:modelValue", false);
}
</script>

<template>
  <Dialog
    :model-value="props.modelValue"
    :title="t('cleanup.batch_result_title')"
    width="620px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <ul class="result-list">
      <li v-for="r in props.reports" :key="r.path" class="result-item">
        <div class="result-item__head">
          <Badge :tone="statusTone(r.status)" :label="statusLabel(r.status)" />
          <span class="result-item__path" :title="r.path">{{ r.path }}</span>
        </div>
        <p class="result-item__detail">{{ itemDetail(r) }}</p>
      </li>
    </ul>
    <template #footer>
      <Button variant="secondary" @click="close">{{ t("common.ok") }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.result-list {
  list-style: none;
  margin: 0;
  padding: 0;
  max-height: 320px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.result-item {
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
}
.result-item__head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.result-item__path {
  flex: 1;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.result-item__detail {
  margin: var(--space-1) 0 0;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
}
</style>