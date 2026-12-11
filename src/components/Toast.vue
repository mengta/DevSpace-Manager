<script setup lang="ts">
import { ToastType } from "@/composables/useToast";

defineProps<{
  id: number;
  type: ToastType;
  message: string;
}>();

const emit = defineEmits<{ close: [number] }>();
</script>

<template>
  <div class="ds-toast" :class="`ds-toast--${type}`" @click="emit('close', id)">
    <span class="ds-toast__icon">
      <template v-if="type === 'success'">✓</template>
      <template v-else-if="type === 'error'">✕</template>
      <template v-else-if="type === 'warning'">⚠</template>
      <template v-else>i</template>
    </span>
    <span class="ds-toast__msg">{{ message }}</span>
  </div>
</template>

<style scoped>
.ds-toast {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  background: var(--bg-elevated);
  border: 1px solid var(--border-strong);
  color: var(--text-primary);
  font-size: var(--font-size-base);
  cursor: pointer;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4);
  min-width: 280px;
  max-width: 420px;
}
.ds-toast__icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  font-size: var(--font-size-sm);
  font-weight: 700;
  flex-shrink: 0;
}
.ds-toast--success .ds-toast__icon {
  background: var(--success);
  color: var(--bg-base);
}
.ds-toast--error .ds-toast__icon {
  background: var(--danger);
  color: var(--bg-base);
}
.ds-toast--warning .ds-toast__icon {
  background: var(--warning);
  color: var(--bg-base);
}
.ds-toast--info .ds-toast__icon {
  background: var(--info);
  color: var(--bg-base);
}
.ds-toast--error {
  border-color: var(--danger);
}
.ds-toast--warning {
  border-color: var(--warning);
}
</style>