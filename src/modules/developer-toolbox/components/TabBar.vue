<script setup lang="ts">
// Tab strip for the toolbox workspace: switch / close / reopen closed tabs.
import { computed } from "vue";
import { useI18n } from "@/i18n";
import ToolIcon from "./ToolIcon.vue";
import { getToolById } from "../registry/toolRegistry";
import { useToolboxTabsStore } from "@/stores/toolboxTabs";

const { t } = useI18n();
const store = useToolboxTabsStore();

const items = computed(() =>
  store.tabs.map((tab) => {
    const tool = getToolById(tab.toolId);
    return { tab, name: tool ? t(tool.nameKey) : tab.toolId, icon: tool?.icon ?? "json" };
  })
);

function close(e: Event, id: string): void {
  e.stopPropagation();
  store.closeTab(id);
}

function onWheel(e: WheelEvent): void {
  const el = e.currentTarget as HTMLElement | null;
  if (el && !e.deltaY) return;
  if (el) el.scrollLeft += (e as WheelEvent).deltaY;
}
</script>

<template>
  <div class="tabbar">
    <div class="tabbar__strip" @wheel="onWheel">
      <div
        v-for="(item, i) in items"
        :key="item.tab.id"
        class="tabbar__tab"
        :class="{ 'tabbar__tab--active': item.tab.id === store.activeTabId }"
        :title="item.name"
        @click="store.activate(item.tab.id)"
        @click.middle.prevent="close($event, item.tab.id)"
      >
        <span class="tabbar__num" v-if="i < 9">{{ i + 1 }}</span>
        <ToolIcon :name="item.icon" :size="13" />
        <span class="tabbar__name">{{ item.name }}</span>
        <button class="tabbar__close" :title="t('tb.tabs.close')" @click="close($event, item.tab.id)">
          <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>
    </div>
    <div class="tabbar__ops">
      <button class="tabbar__op" :title="t('tb.tabs.reopen')" @click="store.reopenClosedTab()">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" />
        </svg>
      </button>
      <button
        class="tabbar__op"
        :title="t('tb.tabs.close_current')"
        :disabled="!store.activeTabId"
        @click="store.activeTabId && store.closeTab(store.activeTabId)"
      >
        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </div>
  </div>
</template>

<style scoped>
.tabbar {
  display: flex;
  align-items: stretch;
  gap: var(--space-2);
  min-height: 36px;
}
.tabbar__strip {
  display: flex;
  align-items: stretch;
  gap: 2px;
  flex: 1;
  min-width: 0;
  overflow-x: auto;
  scrollbar-width: thin;
}
.tabbar__tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 var(--space-2) 0 var(--space-3);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  border-bottom: none;
  border-radius: var(--radius-md) var(--radius-md) 0 0;
  color: var(--text-secondary);
  font-size: var(--font-size-sm);
  cursor: pointer;
  max-width: 200px;
  min-width: 0;
  white-space: nowrap;
  user-select: none;
}
.tabbar__tab:hover {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.tabbar__tab--active {
  background: var(--bg-surface-2);
  border-color: var(--border-focus);
  color: var(--text-bright);
}
.tabbar__num {
  font-size: 10px;
  color: var(--text-muted);
  font-family: var(--font-mono);
}
.tabbar__name {
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}
.tabbar__close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border: none;
  background: transparent;
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  cursor: pointer;
  flex-shrink: 0;
}
.tabbar__close:hover {
  background: var(--bg-hover);
  color: var(--danger);
}
.tabbar__ops {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding-bottom: 2px;
}
.tabbar__op {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  background: transparent;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  cursor: pointer;
}
.tabbar__op:hover:not(:disabled) {
  background: var(--bg-hover);
  color: var(--text-primary);
}
.tabbar__op:disabled {
  opacity: 0.4;
  cursor: default;
}
</style>