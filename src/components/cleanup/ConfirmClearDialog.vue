<script setup lang="ts">
import Dialog from "@/components/Dialog.vue";
import Button from "@/components/Button.vue";
import { useI18n } from "@/i18n";

// R1-08: second confirmation for Dependency-type clears (Q5: dialog +
// confirm=true payload; no typed confirmation string).
const props = defineProps<{
  modelValue: boolean;
  path: string;
  clearTarget?: string;
}>();

const emit = defineEmits<{
  "update:modelValue": [boolean];
  confirm: [];
}>();

const { t } = useI18n();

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
    :title="t('cleanup.confirm_title')"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="confirm-line">{{ t("cleanup.confirm_body") }}</p>
    <p class="confirm-path">{{ props.path }}</p>
    <template #footer>
      <Button variant="ghost" @click="cancel">{{ t("common.cancel") }}</Button>
      <Button variant="danger" @click="doConfirm">
        {{ t("cleanup.confirm_ok") }}
      </Button>
    </template>
  </Dialog>
</template>

<style scoped>
.confirm-line {
  margin: 0 0 var(--space-3);
  color: var(--text-primary);
  line-height: 1.6;
}
.confirm-path {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  background: var(--bg-surface-2);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  word-break: break-all;
}
</style>