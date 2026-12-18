<script setup lang="ts">
// Toolbox workspace: left navigation + tab strip + per-tab tool instances.
// Route-driven: /toolbox (welcome grid) and /toolbox/:toolId (open/activate tab).
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Component } from "vue";
import { useRoute, useRouter } from "vue-router";
import { useI18n } from "@/i18n";
import ToolboxSidebar from "@/modules/developer-toolbox/components/ToolboxSidebar.vue";
import TabBar from "@/modules/developer-toolbox/components/TabBar.vue";
import ToolCard from "@/modules/developer-toolbox/components/ToolCard.vue";
import AlertBar from "@/components/AlertBar.vue";
import { TOOL_CATEGORIES, getAllTools, getToolById } from "@/modules/developer-toolbox/registry/toolRegistry";
import { loadRecent, recordRecent, saveRecent } from "@/modules/developer-toolbox/utils/storage";
import { useToolFavorites } from "@/modules/developer-toolbox/composables/useToolFavorites";
import { useToolboxTabsStore } from "@/stores/toolboxTabs";

const { t } = useI18n();
const route = useRoute();
const router = useRouter();
const store = useToolboxTabsStore();
const { isFavorited, toggleFavorite } = useToolFavorites();

const activeTab = computed(() => store.tabs.find((tab) => tab.id === store.activeTabId) ?? null);
const activeTool = computed(() => (activeTab.value ? getToolById(activeTab.value.toolId) : undefined));

// Lazy component for the active tab; resolved once per tool id.
const comp = shallowRef<Component | null>(null);
const loadError = ref(false);
let loadedToolId = "";

watch(
  [activeTab, activeTool],
  async ([, tool]) => {
    if (!tool) {
      comp.value = null;
      return;
    }
    if (loadedToolId === tool.id && comp.value && !loadError.value) return;
    comp.value = null;
    loadError.value = false;
    try {
      const mod = await tool.component();
      // import() resolves to the module namespace; the SFC lives on `.default`.
      comp.value = mod.default;
      loadedToolId = tool.id;
    } catch {
      loadError.value = true;
    }
    // Record usage: only the tool id and timestamp, never any input content.

    saveRecent(recordRecent(loadRecent(), tool.id));
  },
  { immediate: true }
);

// Route -> tab synchronization (opening a tool via URL or sidebar both land here).
watch(
  () => route.params.toolId,
  (toolId) => {
    if (!toolId) return;
    const tool = getToolById(String(toolId));
    if (!tool) {
      router.replace("/toolbox");
      return;
    }
    store.openTool(String(toolId));
  },
  { immediate: true }
);

// ---- Workspace keyboard shortcuts ----------------------------------------
// Alt+1..9 switch tab · Alt+W close tab · Ctrl+Shift+T reopen closed ·
// Ctrl+Enter run the active tool's primary action.
function onKeydown(e: KeyboardEvent): void {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !e.shiftKey) {
    e.preventDefault();
    store.triggerMainAction(store.activeTabId);
    return;
  }
  if (e.key === "w" && e.altKey) {
    e.preventDefault();
    if (store.activeTabId) store.closeTab(store.activeTabId);
    return;
  }
  if (e.key === "T" && (e.ctrlKey || e.metaKey) && e.shiftKey) {
    e.preventDefault();
    store.reopenClosedTab();
    return;
  }
  if (e.altKey && /^[1-9]$/.test(e.key)) {
    e.preventDefault();
    store.activateNth(Number(e.key));
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));

const welcomeGroups = computed(() =>
  TOOL_CATEGORIES.map((cat) => ({
    cat,
    tools: getAllTools().filter((tool) => tool.category === cat.id),
  }))
);

</script>

<template>
  <div class="tbx">
    <ToolboxSidebar />
    <div class="tbx__main">
      <TabBar v-if="store.tabs.length > 0" />
      <div class="tbx__content" :class="{ 'tbx__content--flush': store.tabs.length > 0 }">
        <!-- No tabs: welcome grid -->
        <template v-if="!store.tabs.length">
          <div class="tbx-welcome">
            <h2 class="page-title">{{ t("tb.title") }}</h2>
            <p class="tbx-welcome__subtitle">{{ t("tb.subtitle") }}</p>
            <template v-for="g in welcomeGroups" :key="g.cat.id">
              <div class="tbx-welcome__cat">{{ t(g.cat.nameKey) }}</div>
              <div class="tbx-welcome__grid">
                <ToolCard
                  v-for="tool in g.tools"
                  :key="tool.id"
                  :tool="tool"
                  :favorited="isFavorited(tool.id)"
                  @toggle-fav="toggleFavorite"
                />
              </div>
            </template>
          </div>
        </template>

        <!-- Active tool instance; key = tab id so each tab keeps its own state. -->
        <template v-else>
          <div v-if="loadError" class="tbx__state">
            <AlertBar tone="danger" :title="t('tb.tool_load_failed')" />
          </div>
          <div v-else-if="!comp" class="tbx__state tbx__state--muted">{{ t("common.loading") }}</div>
          <component :is="comp" v-else :key="activeTab!.id" />
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tbx {
  display: flex;
  gap: var(--space-4);
  height: 100%;
  min-height: 0;
}
.tbx__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.tbx__content {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding-top: var(--space-3);
}
.tbx__content--flush {
  border: 1px solid var(--border-default);
  border-radius: 0 var(--radius-md) var(--radius-md) var(--radius-md);
  background: var(--bg-base);
}
.tbx__state {
  padding: var(--space-5);
}
.tbx__state--muted {
  color: var(--text-muted);
}
.tbx-welcome__subtitle {
  margin: var(--space-1) 0 0;
  color: var(--text-secondary);
}
.tbx-welcome__cat {
  margin: var(--space-5) 0 var(--space-2);
  font-size: var(--font-size-sm);
  font-weight: 600;
  color: var(--text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.tbx-welcome__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: var(--space-3);
}
</style>