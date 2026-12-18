<script setup lang="ts">
// Lightweight monospace textarea editor for tool input/output.
// No heavy code-editor dependency; supports long text via native scrolling.
const props = withDefaults(
  defineProps<{
    modelValue: string;
    readonly?: boolean;
    placeholder?: string;
    minHeight?: number;
    error?: boolean;
  }>(),
  { readonly: false, placeholder: "", minHeight: 140, error: false }
);

const emit = defineEmits<{
  (e: "update:modelValue", v: string): void;
}>();

function onInput(e: Event) {
  emit("update:modelValue", (e.target as HTMLTextAreaElement).value);
}
</script>

<template>
  <textarea
    class="code-input"
    :class="{ 'code-input--readonly': props.readonly, 'code-input--error': props.error }"
    :value="props.modelValue"
    :readonly="props.readonly"
    :placeholder="props.placeholder"
    :style="{ minHeight: `${props.minHeight}px` }"
    spellcheck="false"
    wrap="off"
    @input="onInput"
  />
</template>

<style scoped>
.code-input {
  width: 100%;
  min-height: 140px;
  padding: var(--space-3);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1.6;
  resize: vertical;
  outline: none;
  white-space: pre;
}
.code-input:focus {
  border-color: var(--border-focus);
}
.code-input--readonly {
  background: var(--bg-surface);
  color: var(--text-primary);
  cursor: default;
}
.code-input--error {
  border-color: var(--danger);
}
.code-input::placeholder {
  color: var(--text-muted);
}
</style>