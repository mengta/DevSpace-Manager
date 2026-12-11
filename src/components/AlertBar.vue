<script setup lang="ts">
import { computed } from "vue";

type Tone = "info" | "warning" | "danger" | "success";

const props = withDefaults(
  defineProps<{
    tone?: Tone;
    title?: string;
    dismissible?: boolean;
  }>(),
  { tone: "info", dismissible: false }
);

const emit = defineEmits<{ dismiss: [] }>();

const icon = computed(() => {
  switch (props.tone) {
    case "success":
      return "✓";
    case "warning":
      return "⚠";
    case "danger":
      return "✕";
    default:
      return "i";
  }
});
</script>

<template>
  <div class="ds-alert" :class="`ds-alert--${tone}`">
    <span class="ds-alert__icon">{{ icon }}</span>
    <div class="ds-alert__content">
      <strong v-if="title" class="ds-alert__title">{{ title }}</strong>
      <div class="ds-alert__msg">
        <slot />
      </div>
    </div>
    <button v-if="dismissible" class="ds-alert__close" aria-label="关闭" @click="emit('dismiss')">
      ✕
    </button>
  </div>
</template>

<style scoped>
.ds-alert {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  border: 1px solid;
}
.ds-alert__icon {
  flex-shrink: 0;
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  font-size: var(--font-size-sm);
  font-weight: 700;
}
.ds-alert__content {
  flex: 1;
  min-width: 0;
}
.ds-alert__title {
  display: block;
  color: var(--text-bright);
  margin-bottom: var(--space-1);
}
.ds-alert__msg {
  color: var(--text-primary);
  font-size: var(--font-size-base);
  line-height: 1.5;
}
.ds-alert__close {
  background: none;
  border: none;
  color: var(--text-secondary);
  cursor: pointer;
  padding: var(--space-1);
  border-radius: var(--radius-sm);
}
.ds-alert__close:hover {
  background: var(--bg-hover);
  color: var(--text-bright);
}
.ds-alert--info {
  background: rgba(86, 156, 214, 0.1);
  border-color: var(--info);
}
.ds-alert--info .ds-alert__icon {
  background: var(--info);
  color: var(--bg-base);
}
.ds-alert--warning {
  background: rgba(220, 220, 170, 0.1);
  border-color: var(--warning);
}
.ds-alert--warning .ds-alert__icon {
  background: var(--warning);
  color: var(--bg-base);
}
.ds-alert--danger {
  background: rgba(244, 135, 113, 0.1);
  border-color: var(--danger);
}
.ds-alert--danger .ds-alert__icon {
  background: var(--danger);
  color: var(--bg-base);
}
.ds-alert--success {
  background: rgba(78, 201, 176, 0.1);
  border-color: var(--success);
}
.ds-alert--success .ds-alert__icon {
  background: var(--success);
  color: var(--bg-base);
}
</style>