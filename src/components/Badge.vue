<script setup lang="ts">
import { computed } from "vue";

type Tone = "neutral" | "accent" | "success" | "warning" | "danger" | "info";

const props = withDefaults(
  defineProps<{
    tone?: Tone;
    label: string;
  }>(),
  { tone: "neutral" }
);

const classes = computed(() => ["ds-badge", `ds-badge--${props.tone}`]);
</script>

<template>
  <span :class="classes">{{ label }}</span>
</template>

<style scoped>
.ds-badge {
  display: inline-flex;
  align-items: center;
  padding: 1px var(--space-2);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-xs);
  font-weight: 500;
  line-height: 1.6;
  white-space: nowrap;
}
.ds-badge--neutral {
  background: var(--bg-surface-2);
  color: var(--text-secondary);
}
.ds-badge--accent {
  background: rgba(0, 122, 204, 0.2);
  color: var(--accent-hover);
}
.ds-badge--success {
  background: rgba(78, 201, 176, 0.15);
  color: var(--success);
}
.ds-badge--warning {
  background: rgba(220, 220, 170, 0.15);
  color: var(--warning);
}
.ds-badge--danger {
  background: rgba(244, 135, 113, 0.15);
  color: var(--danger);
}
.ds-badge--info {
  background: rgba(86, 156, 214, 0.15);
  color: var(--info);
}
</style>