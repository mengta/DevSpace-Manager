<script setup lang="ts">
import { watch } from "vue";

const props = withDefaults(
  defineProps<{
    modelValue: boolean;
    title?: string;
    width?: string;
    closeOnOverlay?: boolean;
  }>(),
  { width: "480px", closeOnOverlay: true }
);

const emit = defineEmits<{ "update:modelValue": [boolean] }>();

function close() {
  emit("update:modelValue", false);
}

function onOverlay() {
  if (props.closeOnOverlay) close();
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") close();
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) document.addEventListener("keydown", onKey);
    else document.removeEventListener("keydown", onKey);
  }
);
</script>

<template>
  <Teleport to="body">
    <Transition name="ds-dialog">
      <div v-if="modelValue" class="ds-dialog__overlay" @click.self="onOverlay">
        <div class="ds-dialog" :style="{ width }" role="dialog" aria-modal="true">
          <header class="ds-dialog__header">
            <h3 class="ds-dialog__title">{{ title }}</h3>
            <button class="ds-dialog__close" aria-label="关闭" @click="close">✕</button>
          </header>
          <div class="ds-dialog__body">
            <slot />
          </div>
          <footer v-if="$slots.footer" class="ds-dialog__footer">
            <slot name="footer" />
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.ds-dialog__overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.5);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}
.ds-dialog {
  background: var(--bg-elevated);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-lg);
  max-height: 85vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5);
}
.ds-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-4) var(--space-5);
  border-bottom: 1px solid var(--border-default);
}
.ds-dialog__title {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: 600;
  color: var(--text-bright);
}
.ds-dialog__close {
  background: none;
  border: none;
  color: var(--text-secondary);
  font-size: var(--font-size-base);
  cursor: pointer;
  padding: var(--space-1);
  border-radius: var(--radius-sm);
}
.ds-dialog__close:hover {
  background: var(--bg-hover);
  color: var(--text-bright);
}
.ds-dialog__body {
  padding: var(--space-5);
  overflow-y: auto;
  flex: 1;
}
.ds-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-5);
  border-top: 1px solid var(--border-default);
}
.ds-dialog-enter-active,
.ds-dialog-leave-active {
  transition: opacity 0.15s;
}
.ds-dialog-enter-active .ds-dialog,
.ds-dialog-leave-active .ds-dialog {
  transition: transform 0.15s;
}
.ds-dialog-enter-from,
.ds-dialog-leave-to {
  opacity: 0;
}
.ds-dialog-enter-from .ds-dialog,
.ds-dialog-leave-to .ds-dialog {
  transform: scale(0.96);
}
</style>