<script setup lang="ts">
// Unified tool workspace layout: header / main / footer.
// Header: icon, name, description, favorite toggle (self-contained).
// Rendered inside a workspace tab, so there is no back button.
import { computed } from "vue";
import ToolIcon from "./ToolIcon.vue";
import { useI18n } from "@/i18n";
import { useToolFavorites } from "../composables/useToolFavorites";
import type { ToolboxTool } from "../types/toolbox";
// Shared non-scoped classes for all tool panes/actions/status.
import "./toolShared.css";

const props = defineProps<{
  tool: ToolboxTool;
}>();

const { t } = useI18n();
const { isFavorited, toggleFavorite } = useToolFavorites();

const name = computed(() => t(props.tool.nameKey));
const desc = computed(() => t(props.tool.descKey));
const favorited = computed(() => isFavorited(props.tool.id));
</script>

<template>
  <div class="tool-ws">
    <header class="tool-ws__header">
      <div class="tool-ws__icon-wrap">
        <ToolIcon :name="props.tool.icon" :size="22" />
      </div>
      <div class="tool-ws__titles">
        <h2 class="tool-ws__name">{{ name }}</h2>
        <p class="tool-ws__desc">{{ desc }}</p>
      </div>
      <button
        class="tool-ws__fav"
        :class="{ 'tool-ws__fav--on': favorited }"
        :title="favorited ? t('tb.fav.remove') : t('tb.fav.add')"
        @click="toggleFavorite(props.tool.id)"
      >
        <svg width="18" height="18" viewBox="0 0 24 24" :fill="favorited ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
          <path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1.1 5.8-5.3-2.8-5.3 2.8 1.1-5.8L3.5 9.7l5.9-.8z" />
        </svg>
      </button>
    </header>

    <div class="tool-ws__main">
      <slot />
    </div>

    <footer v-if="$slots.footer" class="tool-ws__footer">
      <slot name="footer" />
    </footer>
  </div>
</template>

<style scoped>
.tool-ws {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-width: 1400px;
  margin: 0 auto;
  height: 100%;
}
.tool-ws__header {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.tool-ws__back {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  background: transparent;
  border: none;
  color: var(--text-secondary);
  font-family: inherit;
  font-size: var(--font-size-sm);
  cursor: pointer;
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
}
.tool-ws__back:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.tool-ws__icon-wrap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: var(--radius-md);
  background: var(--bg-surface-2);
  border: 1px solid var(--border-default);
}
.tool-ws__titles {
  flex: 1;
  min-width: 0;
}
.tool-ws__name {
  margin: 0;
  font-size: var(--font-size-xl);
  font-weight: 600;
  color: var(--text-bright);
}
.tool-ws__desc {
  margin: 2px 0 0;
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
}
.tool-ws__fav {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  background: transparent;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  color: var(--text-muted);
  cursor: pointer;
  transition: color 0.12s, background 0.12s;
}
.tool-ws__fav:hover {
  background: var(--bg-hover);
  color: var(--warning);
}
.tool-ws__fav--on {
  color: var(--warning);
}
.tool-ws__main {
  flex: 1;
  min-height: 0;
}
.tool-ws__footer {
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-surface);
  display: flex;
  align-items: center;
  gap: var(--space-4);
  font-size: var(--font-size-sm);
  color: var(--text-secondary);
  flex-wrap: wrap;
}
</style>