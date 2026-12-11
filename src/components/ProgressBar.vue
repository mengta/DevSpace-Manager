<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    value: number;
    max?: number;
    label?: string;
    showPercent?: boolean;
    status?: "default" | "success" | "danger";
  }>(),
  { max: 100, showPercent: true, status: "default" }
);

const percent = computed(() => {
  if (props.max <= 0) return 0;
  return Math.min(100, Math.round((props.value / props.max) * 100));
});
</script>

<template>
  <div class="ds-progress">
    <div v-if="label || showPercent" class="ds-progress__head">
      <span v-if="label" class="ds-progress__label">{{ label }}</span>
      <span v-if="showPercent" class="ds-progress__pct">{{ percent }}%</span>
    </div>
    <div class="ds-progress__track">
      <div
        class="ds-progress__bar"
        :class="`ds-progress__bar--${status}`"
        :style="{ width: `${percent}%` }"
      />
    </div>
  </div>
</template>

<style scoped>
.ds-progress {
  width: 100%;
}
.ds-progress__head {
  display: flex;
  justify-content: space-between;
  margin-bottom: var(--space-1);
  font-size: var(--font-size-sm);
}
.ds-progress__label {
  color: var(--text-secondary);
}
.ds-progress__pct {
  color: var(--text-primary);
  font-variant-numeric: tabular-nums;
}
.ds-progress__track {
  height: 6px;
  background: var(--bg-surface-2);
  border-radius: 3px;
  overflow: hidden;
}
.ds-progress__bar {
  height: 100%;
  background: var(--accent);
  border-radius: 3px;
  transition: width 0.2s ease;
}
.ds-progress__bar--success {
  background: var(--success);
}
.ds-progress__bar--danger {
  background: var(--danger);
}
</style>