<script setup lang="ts">
import { ref } from "vue";

withDefaults(
  defineProps<{
    text: string;
    placement?: "top" | "bottom" | "left" | "right";
  }>(),
  { placement: "top" }
);

const visible = ref(false);
</script>

<template>
  <span
    class="ds-tooltip-wrap"
    @mouseenter="visible = true"
    @mouseleave="visible = false"
    @focus="visible = true"
    @blur="visible = false"
  >
    <slot />
    <Transition name="ds-tooltip">
      <span v-if="visible" class="ds-tooltip" :class="`ds-tooltip--${placement}`" role="tooltip">
        {{ text }}
      </span>
    </Transition>
  </span>
</template>

<style scoped>
.ds-tooltip-wrap {
  position: relative;
  display: inline-flex;
}
.ds-tooltip {
  position: absolute;
  background: var(--bg-elevated);
  color: var(--text-primary);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  padding: var(--space-1) var(--space-2);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  z-index: 900;
  pointer-events: none;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
}
.ds-tooltip--top {
  bottom: 100%;
  left: 50%;
  transform: translateX(-50%);
  margin-bottom: var(--space-1);
}
.ds-tooltip--bottom {
  top: 100%;
  left: 50%;
  transform: translateX(-50%);
  margin-top: var(--space-1);
}
.ds-tooltip--left {
  right: 100%;
  top: 50%;
  transform: translateY(-50%);
  margin-right: var(--space-1);
}
.ds-tooltip--right {
  left: 100%;
  top: 50%;
  transform: translateY(-50%);
  margin-left: var(--space-1);
}
.ds-tooltip-enter-active,
.ds-tooltip-leave-active {
  transition: opacity 0.1s;
}
.ds-tooltip-enter-from,
.ds-tooltip-leave-to {
  opacity: 0;
}
</style>