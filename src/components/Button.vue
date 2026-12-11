<script setup lang="ts">
import { computed } from "vue";

type Variant = "primary" | "secondary" | "danger" | "ghost";
type Size = "sm" | "md" | "lg";

const props = withDefaults(
  defineProps<{
    variant?: Variant;
    size?: Size;
    disabled?: boolean;
    loading?: boolean;
    block?: boolean;
  }>(),
  { variant: "primary", size: "md", disabled: false, loading: false, block: false }
);

const classes = computed(() => [
  "ds-btn",
  `ds-btn--${props.variant}`,
  `ds-btn--${props.size}`,
  { "ds-btn--block": props.block, "ds-btn--loading": props.loading },
]);
</script>

<template>
  <button :class="classes" :disabled="disabled || loading">
    <span v-if="loading" class="ds-btn__spinner" />
    <slot />
  </button>
</template>

<style scoped>
.ds-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  cursor: pointer;
  font-family: inherit;
  font-weight: 500;
  transition: background 0.12s, border-color 0.12s, color 0.12s, opacity 0.12s;
  white-space: nowrap;
}
.ds-btn:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.ds-btn--sm {
  padding: var(--space-1) var(--space-3);
  font-size: var(--font-size-sm);
}
.ds-btn--md {
  padding: var(--space-2) var(--space-4);
  font-size: var(--font-size-base);
}
.ds-btn--lg {
  padding: var(--space-3) var(--space-5);
  font-size: var(--font-size-lg);
}
.ds-btn--block {
  width: 100%;
}
.ds-btn--primary {
  background: var(--accent);
  color: var(--text-bright);
}
.ds-btn--primary:hover:not(:disabled) {
  background: var(--accent-hover);
}
.ds-btn--secondary {
  background: var(--bg-surface-2);
  color: var(--text-primary);
  border-color: var(--border-default);
}
.ds-btn--secondary:hover:not(:disabled) {
  background: var(--bg-hover);
}
.ds-btn--danger {
  background: var(--danger);
  color: var(--bg-base);
}
.ds-btn--danger:hover:not(:disabled) {
  opacity: 0.88;
}
.ds-btn--ghost {
  background: transparent;
  color: var(--text-secondary);
}
.ds-btn--ghost:hover:not(:disabled) {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.ds-btn__spinner {
  width: 14px;
  height: 14px;
  border: 2px solid currentColor;
  border-top-color: transparent;
  border-radius: 50%;
  animation: ds-btn-spin 0.6s linear infinite;
}
@keyframes ds-btn-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>