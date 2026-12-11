<script setup lang="ts">
withDefaults(
  defineProps<{
    title?: string;
    subtitle?: string;
    elevation?: boolean;
  }>(),
  { elevation: false }
);
</script>

<template>
  <section class="ds-card" :class="{ 'ds-card--elevated': elevation }">
    <header v-if="title || $slots.header" class="ds-card__header">
      <slot name="header">
        <div class="ds-card__titles">
          <h3 class="ds-card__title">{{ title }}</h3>
          <p v-if="subtitle" class="ds-card__subtitle">{{ subtitle }}</p>
        </div>
      </slot>
      <div v-if="$slots.actions" class="ds-card__actions">
        <slot name="actions" />
      </div>
    </header>
    <div class="ds-card__body">
      <slot />
    </div>
    <footer v-if="$slots.footer" class="ds-card__footer">
      <slot name="footer" />
    </footer>
  </section>
</template>

<style scoped>
.ds-card {
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  overflow: hidden;
}
.ds-card--elevated {
  background: var(--bg-elevated);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
}
.ds-card__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-4);
  border-bottom: 1px solid var(--border-default);
}
.ds-card__titles {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.ds-card__title {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: 600;
  color: var(--text-bright);
}
.ds-card__subtitle {
  margin: 0;
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.ds-card__actions {
  display: flex;
  gap: var(--space-2);
}
.ds-card__body {
  padding: var(--space-4);
}
.ds-card__footer {
  padding: var(--space-3) var(--space-4);
  border-top: 1px solid var(--border-default);
  background: var(--bg-surface-2);
}
</style>