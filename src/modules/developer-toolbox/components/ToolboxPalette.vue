<script setup lang="ts">
// Global Ctrl+K command palette: fuzzy tool search + keyboard navigation.
import { computed, nextTick, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "@/i18n";
import ToolIcon from "./ToolIcon.vue";
import { searchTools } from "../registry/toolRegistry";
import { useToolFavorites } from "../composables/useToolFavorites";
import { useToolPalette } from "../composables/useToolPalette";
import { useToolboxTabsStore } from "@/stores/toolboxTabs";

const { t, locale } = useI18n();
const router = useRouter();
const store = useToolboxTabsStore();
const { paletteOpen, closePalette } = useToolPalette();
const { favorites } = useToolFavorites();

const query = ref("");
const cursor = ref(0);
const inputRef = ref<HTMLInputElement | null>(null);

function resolveName(tool: { nameKey: string }): string {
  return t(tool.nameKey);
}

const results = computed(() => {
  const list = searchTools(query.value, resolveName);
  if (query.value.trim()) return list;
  // Empty query: favorites first, then all tools in registry order.
  return [...list].sort((a, b) => {
    const fa = favorites.value.includes(a.id) ? 0 : 1;
    const fb = favorites.value.includes(b.id) ? 0 : 1;
    return fa - fb;
  });
});

watch(paletteOpen, async (open) => {
  if (open) {
    query.value = "";
    cursor.value = 0;
    await nextTick();
    inputRef.value?.focus();
  }
});

watch(query, () => {
  cursor.value = 0;
});

function openTool(id: string): void {
  closePalette();
  store.openTool(id);
  router.push(`/toolbox/${id}`);
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") {
    e.preventDefault();
    closePalette();
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    cursor.value = Math.min(cursor.value + 1, results.value.length - 1);
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    cursor.value = Math.max(cursor.value - 1, 0);
  } else if (e.key === "Enter") {
    e.preventDefault();
    const tool = results.value[cursor.value];
    if (tool) openTool(tool.id);
  }
}

void locale;
</script>

<template>
  <Teleport to="body">
    <div v-if="paletteOpen" class="palette-overlay" @click.self="closePalette">
      <div class="palette" role="dialog" @keydown="onKeydown">
        <div class="palette__input-row">
          <span class="palette__hint">{{ t("tb.palette.hint") }}</span>
          <input
            ref="inputRef"
            v-model="query"
            class="palette__input"
            :placeholder="t('tb.palette.placeholder')"
            spellcheck="false"
          />
          <button class="palette__esc" :title="t('tb.palette.close')" @click="closePalette">Esc</button>
        </div>
        <ul class="palette__list">
          <li
            v-for="(tool, i) in results"
            :key="tool.id"
            class="palette__item"
            :class="{ 'palette__item--active': i === cursor }"
            @mousemove="cursor = i"
            @click="openTool(tool.id)"
          >
            <ToolIcon :name="tool.icon" :size="16" />
            <span class="palette__name">{{ t(tool.nameKey) }}</span>
            <span class="palette__desc">{{ t(tool.descKey) }}</span>
            <span v-if="favorites.includes(tool.id)" class="palette__fav">★</span>
          </li>
          <li v-if="results.length === 0" class="palette__empty">{{ t("tb.empty_search") }}</li>
        </ul>
        <div class="palette__footer">
          <span>↑↓ {{ t("tb.palette.navigate") }}</span>
          <span>Enter {{ t("tb.palette.open") }}</span>
          <span>Esc {{ t("tb.palette.close") }}</span>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.palette-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.45);
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 12vh;
  z-index: 1000;
}
.palette {
  width: min(560px, 92vw);
  background: var(--bg-surface);
  border: 1px solid var(--border-focus);
  border-radius: var(--radius-lg, 10px);
  box-shadow: 0 16px 48px rgba(0, 0, 0, 0.5);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
.palette__input-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-bottom: 1px solid var(--border-default);
}
.palette__hint {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--text-muted);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  padding: 1px 6px;
  white-space: nowrap;
}
.palette__input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  color: var(--text-primary);
  font-size: var(--font-size-base);
  font-family: inherit;
}
.palette__esc {
  background: transparent;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  font-size: var(--font-size-xs);
  padding: 1px 6px;
  cursor: pointer;
}
.palette__list {
  list-style: none;
  margin: 0;
  padding: var(--space-1);
  max-height: 340px;
  overflow-y: auto;
}
.palette__item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  cursor: pointer;
  color: var(--text-primary);
}
.palette__item--active {
  background: var(--bg-active);
}
.palette__name {
  font-size: var(--font-size-sm);
  font-weight: 600;
  white-space: nowrap;
}
.palette__desc {
  flex: 1;
  min-width: 0;
  font-size: var(--font-size-xs);
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.palette__fav {
  color: var(--warning);
  font-size: var(--font-size-xs);
}
.palette__empty {
  padding: var(--space-4);
  color: var(--text-muted);
  font-size: var(--font-size-sm);
  text-align: center;
}
.palette__footer {
  display: flex;
  gap: var(--space-4);
  padding: var(--space-2) var(--space-3);
  border-top: 1px solid var(--border-default);
  font-size: var(--font-size-xs);
  color: var(--text-muted);
}
</style>