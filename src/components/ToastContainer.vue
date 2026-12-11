<script setup lang="ts">
import { useToast } from "@/composables/useToast";
import ToastItem from "./Toast.vue";

const { toasts, remove } = useToast();
</script>

<template>
  <Teleport to="body">
    <div class="ds-toast-container">
      <TransitionGroup name="ds-toast-list">
        <ToastItem
          v-for="t in toasts"
          :key="t.id"
          :id="t.id"
          :type="t.type"
          :message="t.message"
          @close="remove"
        />
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.ds-toast-container {
  position: fixed;
  top: var(--space-5);
  right: var(--space-5);
  z-index: 1100;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  pointer-events: none;
}
.ds-toast-container > * {
  pointer-events: auto;
}
.ds-toast-list-enter-active,
.ds-toast-list-leave-active {
  transition: all 0.2s ease;
}
.ds-toast-list-enter-from {
  opacity: 0;
  transform: translateX(40px);
}
.ds-toast-list-leave-to {
  opacity: 0;
  transform: translateX(40px);
}
</style>