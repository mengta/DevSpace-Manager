<script setup lang="ts">
// Shared toolbar for every tool workspace: tool-specific actions (slot)
// plus the common clear / paste / copy / sample buttons.
import { useI18n } from "@/i18n";
import Button from "@/components/Button.vue";

withDefaults(
  defineProps<{
    hasOutput?: boolean;
    hasInput?: boolean;
    /** Offer the "swap input/output" action. */
    swapable?: boolean;
  }>(),
  { hasOutput: false, hasInput: false, swapable: false }
);

const emit = defineEmits<{
  (e: "clear"): void;
  (e: "paste"): void;
  (e: "copy-input"): void;
  (e: "copy-output"): void;
  (e: "copy-result"): void;
  (e: "sample"): void;
  (e: "swap"): void;
}>();

const { t } = useI18n();
</script>

<template>
  <div class="tool-toolbar">
    <div class="tool-toolbar__actions">
      <slot />
    </div>
    <div class="tool-toolbar__common">
      <Button variant="secondary" size="sm" :disabled="!hasInput" @click="emit('sample')">
        {{ t("tb.common.sample") }}
      </Button>
      <Button variant="secondary" size="sm" @click="emit('paste')">
        {{ t("tb.common.paste") }}
      </Button>
      <Button variant="secondary" size="sm" :disabled="!hasInput" @click="emit('copy-input')">
        {{ t("tb.common.copy_input") }}
      </Button>
      <Button variant="secondary" size="sm" :disabled="!hasOutput" @click="emit('copy-output')">
        {{ t("tb.common.copy_output") }}
      </Button>
      <Button variant="secondary" size="sm" :disabled="!hasInput || !hasOutput" :title="t('tb.common.swap')" @click="emit('swap')">
        {{ t("tb.common.swap") }}
      </Button>
      <Button variant="secondary" size="sm" :disabled="!hasInput && !hasOutput" @click="emit('clear')">
        {{ t("tb.common.clear") }}
      </Button>
    </div>
  </div>
</template>

<style scoped>
.tool-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
  margin-bottom: var(--space-3);
}
.tool-toolbar__actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
.tool-toolbar__common {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}
</style>