<script setup lang="ts">
// Left navigation for the toolbox workspace: search, favorites, categories,
// recent tools and the processing history (metadata only).
import { computed, ref, watch } from "vue";
import { useRoute } from "vue-router";
import { useI18n } from "@/i18n";
import ToolIcon from "./ToolIcon.vue";
import { TOOL_CATEGORIES, getAllTools, getToolById, searchTools } from "../registry/toolRegistry";
import { useToolFavorites } from "../composables/useToolFavorites";
import { useToolPalette } from "../composables/useToolPalette";
import { useToolboxTabsStore } from "@/stores/toolboxTabs";
import {
  clearHistory,
  loadHistory,
  loadRecent,
  type HistoryEntry,
} from "../utils/storage";

const { t, locale } = useI18n();
const route = useRoute();
const store = useToolboxTabsStore();
const { favorites, toggleFavorite } = useToolFavorites();
const { openPalette } = useToolPalette();

const query = ref("");
const historyOpen = ref(true);
const history = ref<HistoryEntry[]>(loadHistory());

// Refresh history whenever navigation happens (cheap, metadata only).
watch(() => route.fullPath, () => {
  history.value = loadHistory();
});

function resolveName(tool: { nameKey: string }): string {
  return t(tool.nameKey);
}

const filtered = computed(() => searchTools(query.value, resolveName));

const grouped = computed(() =>
  TOOL_CATEGORIES.map((cat) => ({
    cat,
    tools: filtered.value.filter((tool) => tool.category === cat.id),
  })).filter((g) => g.tools.length > 0)
);

const favTools = computed(() =>
  favorites.value
    .map((id) => getToolById(id))
    .filter((t): t is NonNullable<ReturnType<typeof getToolById>> => !!t)
);

const recentTools = computed(() =>
  loadRecent()
    .map((e) => getToolById(e.id))
    .filter((t): t is NonNullable<ReturnType<typeof getToolById>> => !!t)
    .slice(0, 6)
);

const historyItems = computed(() =>
  history.value
    .map((h) => ({ entry: h, tool: getToolById(h.toolId) }))
    .filter((x): x is { entry: HistoryEntry; tool: NonNullable<ReturnType<typeof getToolById>> } => !!x.tool)
    .slice(0, 10)
);

function open(id: string): void {
  store.openTool(id);
}

function onClearHistory(): void {
  clearHistory();
  history.value = [];
}

void locale;
void getAllTools;
</script>

<template>
  <aside class="tbx-side">
    <div class="tbx-side__search-row">
      <input
        v-model="query"
        class="tbx-side__search"
        :placeholder="t('tb.search_placeholder')"
        spellcheck="false"
      />
      <button class="tbx-side__kbd" :title="t('tb.palette.title')" @click="openPalette">
        Ctrl+K
      </button>
    </div>

    <div v-if="favTools.length" class="tbx-side__section">
      <div class="tbx-side__title">{{ t("tb.side.favorites") }}</div>
      <button
        v-for="tool in favTools"
        :key="tool.id"
        class="tbx-side__item"
        :class="{ 'tbx-side__item--active': route.params.toolId === tool.id }"
        @click="open(tool.id)"
      >
        <ToolIcon :name="tool.icon" :size="14" />
        <span class="tbx-side__label">{{ t(tool.nameKey) }}</span>
        <span class="tbx-side__star" :title="t('tb.fav.remove')" @click.stop="toggleFavorite(tool.id)">★</span>
      </button>
    </div>

    <div v-if="recentTools.length && !query" class="tbx-side__section">
      <div class="tbx-side__title">{{ t("tb.recent") }}</div>
      <button
        v-for="tool in recentTools"
        :key="tool.id"
        class="tbx-side__item"
        :class="{ 'tbx-side__item--active': route.params.toolId === tool.id }"
        @click="open(tool.id)"
      >
        <ToolIcon :name="tool.icon" :size="14" />
        <span class="tbx-side__label">{{ t(tool.nameKey) }}</span>
      </button>
    </div>

    <div v-for="g in grouped" :key="g.cat.id" class="tbx-side__section">
      <div class="tbx-side__title">{{ t(g.cat.nameKey) }}</div>
      <button
        v-for="tool in g.tools"
        :key="tool.id"
        class="tbx-side__item"
        :class="{ 'tbx-side__item--active': route.params.toolId === tool.id }"
        @click="open(tool.id)"
      >
        <ToolIcon :name="tool.icon" :size="14" />
        <span class="tbx-side__label">{{ t(tool.nameKey) }}</span>
        <span
          class="tbx-side__star tbx-side__star--dim"
          :class="{ 'tbx-side__star--on': favorites.includes(tool.id) }"
          :title="favorites.includes(tool.id) ? t('tb.fav.remove') : t('tb.fav.add')"
          @click.stop="toggleFavorite(tool.id)"
        >★</span>
      </button>
    </div>

    <div v-if="historyItems.length" class="tbx-side__section">
      <button class="tbx-side__title tbx-side__title--btn" @click="historyOpen = !historyOpen">
        {{ t("tb.side.history") }}
        <span class="tbx-side__caret">{{ historyOpen ? "▾" : "▸" }}</span>
      </button>
      <template v-if="historyOpen">
        <button
          v-for="item in historyItems"
          :key="item.entry.ts + item.entry.toolId"
          class="tbx-side__item tbx-side__item--history"
          :title="t('tb.side.history_hint', { action: item.entry.action })"
          @click="open(item.entry.toolId)"
        >
          <ToolIcon :name="item.tool.icon" :size="14" />
          <span class="tbx-side__label">{{ t(item.tool.nameKey) }}</span>
          <span class="tbx-side__meta">{{ item.entry.action }}</span>
        </button>
        <button class="tbx-side__clear" @click="onClearHistory">{{ t("tb.side.clear_history") }}</button>
      </template>
    </div>

    <div v-if="grouped.length === 0" class="tbx-side__empty">{{ t("tb.empty_search") }}</div>
  </aside>
</template>

<style scoped>
.tbx-side {
  width: 230px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  overflow-y: auto;
  padding-right: var(--space-2);
}
.tbx-side__search-row {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}
.tbx-side__search {
  flex: 1;
  min-width: 0;
  padding: var(--space-1) var(--space-2);
  background: var(--bg-base);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-primary);
  font-size: var(--font-size-sm);
  font-family: inherit;
  outline: none;
}
.tbx-side__search:focus {
  border-color: var(--border-focus);
}
.tbx-side__kbd {
  flex-shrink: 0;
  background: transparent;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 10px;
  padding: 3px 5px;
  cursor: pointer;
}
.tbx-side__kbd:hover {
  color: var(--text-primary);
  background: var(--bg-hover);
}
.tbx-side__section {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.tbx-side__title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-1) var(--space-2);
  font-size: var(--font-size-xs);
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.tbx-side__title--btn {
  background: transparent;
  border: none;
  cursor: pointer;
  font-family: inherit;
}
.tbx-side__caret {
  color: var(--text-muted);
}
.tbx-side__item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  background: transparent;
  border: none;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
  font-family: inherit;
  text-align: left;
  cursor: pointer;
  min-width: 0;
}
.tbx-side__item:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.tbx-side__item--active {
  background: var(--bg-active);
  color: var(--text-bright);
}
.tbx-side__label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tbx-side__star {
  color: var(--warning);
  font-size: var(--font-size-xs);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.1s;
}
.tbx-side__star--on {
  opacity: 1;
}
.tbx-side__star--dim {
  color: var(--text-muted);
}
.tbx-side__item:hover .tbx-side__star {
  opacity: 1;
}
.tbx-side__item--history .tbx-side__star {
  display: none;
}
.tbx-side__meta {
  font-size: 10px;
  color: var(--text-muted);
  font-family: var(--font-mono);
}
.tbx-side__clear {
  align-self: flex-start;
  background: transparent;
  border: none;
  color: var(--text-muted);
  font-size: var(--font-size-xs);
  cursor: pointer;
  padding: var(--space-1) var(--space-2);
}
.tbx-side__clear:hover {
  color: var(--danger);
}
.tbx-side__empty {
  padding: var(--space-3);
  color: var(--text-muted);
  font-size: var(--font-size-sm);
}
</style>