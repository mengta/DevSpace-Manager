<script setup lang="ts">
// Toolbox search input. Exposes focus() for the global Ctrl+K shortcut.
import { ref } from "vue";
import { useI18n } from "@/i18n";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    placeholder?: string;
  }>(),
  { placeholder: "" }
);

const emit = defineEmits<{
  (e: "update:modelValue", v: string): void;
}>();

const { t } = useI18n();
const inputEl = ref<HTMLInputElement | null>(null);

function onInput(e: Event) {
  emit("update:modelValue", (e.target as HTMLInputElement).value);
}

defineExpose({
  focus: () => inputEl.value?.focus(),
});
</script>

<template>
  <div class="tb-search">
    <svg class="tb-search__icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
      <circle cx="10.5" cy="10.5" r="6" />
      <path d="M15.2 15.2L20 20" />
    </svg>
    <input
      ref="inputEl"
      class="tb-search__input"
      type="text"
      :value="props.modelValue"
      :placeholder="props.placeholder"
      @input="onInput"
    />
    <span class="tb-search__hint" :title="t('tb.search_shortcut')">Ctrl+K</span>
  </div>
</template>

<style scoped>
.tb-search {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-3);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  min-width: 220px;
}
.tb-search:focus-within {
  border-color: var(--border-focus);
}
.tb-search__icon {
  color: var(--text-muted);
  flex-shrink: 0;
}
.tb-search__input {
  flex: 1;
  background: transparent;
  border: none;
  outline: none;
  color: var(--text-primary);
  font-family: inherit;
  font-size: var(--font-size-base);
  padding: var(--space-2) 0;
  min-width: 0;
}
.tb-search__input::placeholder {
  color: var(--text-muted);
}
.tb-search__hint {
  font-size: var(--font-size-xs);
  color: var(--text-muted);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  padding: 1px 5px;
  white-space: nowrap;
}
</style>