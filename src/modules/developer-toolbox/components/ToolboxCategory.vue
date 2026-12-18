<script setup lang="ts">
// Category section: localized title + card grid.
import { useI18n } from "@/i18n";

defineProps<{
  nameKey: string;
}>();

const { t } = useI18n();
</script>

<template>
  <section class="tb-cat">
    <h3 class="tb-cat__title">{{ t(nameKey) }}</h3>
    <div class="tb-cat__grid">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.tb-cat__title {
  margin: 0 0 var(--space-2);
  font-size: var(--font-size-sm);
  font-weight: 600;
  color: var(--text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.tb-cat__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: var(--space-3);
}
</style>