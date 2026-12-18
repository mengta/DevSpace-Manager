import { reactive, ref } from "vue";
import { defineStore } from "pinia";
import { getToolById } from "@/modules/developer-toolbox/registry/toolRegistry";
import {
  loadClosedToolTabs,
  loadToolTabs,
  saveClosedToolTabs,
  saveToolTabs,
  type StoredToolTab,
} from "@/modules/developer-toolbox/utils/storage";

/**
 * Toolbox multi-tab workspace state.
 * Tabs are persisted (ids only); per-tab tool sessions live in memory only —
 * user input content is never written to storage (security requirement).
 */

export interface ToolTab extends StoredToolTab {}

let tabCounter = 0;

function nextTabId(): string {
  tabCounter += 1;
  return `tab-${Date.now().toString(36)}-${tabCounter}`;
}

function restoreCounterFrom(tabs: StoredToolTab[]): void {
  for (const t of tabs) {
    const m = /^tab-\w+-(\d+)$/.exec(t.id);
    if (m) {
      const n = Number(m[1]);
      if (Number.isFinite(n) && n > tabCounter) tabCounter = n;
    }
  }
}

export const useToolboxTabsStore = defineStore("toolboxTabs", () => {
  // Only tabs whose tool still exists in the registry survive a reload.
  const tabs = ref<ToolTab[]>(loadToolTabs().filter((t) => getToolById(t.toolId)));
  const closedTabs = ref<ToolTab[]>(loadClosedToolTabs().filter((t) => getToolById(t.toolId)));
  restoreCounterFrom(tabs.value);
  const activeTabId = ref<string | null>(tabs.value[0]?.id ?? null);

  /** Per-tab tool state (inputs/outputs/mode). Memory only. */
  const sessions = reactive<Record<string, Record<string, unknown>>>({});

  /** Registered primary actions (Ctrl+Enter), keyed by tab id. Not reactive. */
  const mainActions = new Map<string, () => void>();

  function persist(): void {
    saveToolTabs(tabs.value.map((t) => ({ id: t.id, toolId: t.toolId })));
    saveClosedToolTabs(closedTabs.value.map((t) => ({ id: t.id, toolId: t.toolId })));
  }

  /** Open (or activate) a tool; returns the tab id. */
  function openTool(toolId: string): string {
    const existing = tabs.value.find((t) => t.toolId === toolId);
    if (existing) {
      activate(existing.id);
      return existing.id;
    }
    const tab: ToolTab = { id: nextTabId(), toolId };
    tabs.value = [...tabs.value, tab];
    activate(tab.id);
    persist();
    return tab.id;
  }

  function activate(id: string): void {
    if (tabs.value.some((t) => t.id === id)) activeTabId.value = id;
  }

  function closeTab(id: string): void {
    const idx = tabs.value.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const [removed] = tabs.value.splice(idx, 1);
    if (removed) closedTabs.value = [removed, ...closedTabs.value.filter((t) => t.toolId !== removed.toolId)].slice(0, 10);
    delete sessions[id];
    mainActions.delete(id);
    if (activeTabId.value === id) {
      activeTabId.value = tabs.value[Math.min(idx, tabs.value.length - 1)]?.id ?? null;
    }
    persist();
  }

  /** Reopen the most recently closed tab; returns its id or null. */
  function reopenClosedTab(): string | null {
    const [tab] = closedTabs.value.splice(0, 1);
    if (!tab) return null;
    tabs.value = [...tabs.value, tab];
    activate(tab.id);
    persist();
    return tab.id;
  }

  /** Activate the n-th tab (1-based). Returns true when it exists. */
  function activateNth(n: number): boolean {
    const tab = tabs.value[n - 1];
    if (!tab) return false;
    activate(tab.id);
    return true;
  }

  function ensureSession(tabId: string, defaults: Record<string, unknown>): Record<string, unknown> {
    let s = sessions[tabId];
    if (!s) {
      s = reactive({ ...defaults }) as Record<string, unknown>;
      sessions[tabId] = s;
      return s;
    }
    // Fill in keys added by later app versions.
    for (const [k, v] of Object.entries(defaults)) {
      if (!(k in s)) s[k] = v;
    }
    return s;
  }

  function setMainAction(tabId: string, fn: () => void): void {
    mainActions.set(tabId, fn);
  }

  function clearMainAction(tabId: string, fn: () => void): void {
    // Only clear if it is still the same handler (tab may have been re-created).
    if (mainActions.get(tabId) === fn) mainActions.delete(tabId);
  }

  function triggerMainAction(tabId: string | null): void {
    if (!tabId) return;
    const fn = mainActions.get(tabId);
    if (fn) fn();
  }

  return {
    tabs,
    closedTabs,
    activeTabId,
    openTool,
    activate,
    closeTab,
    reopenClosedTab,
    activateNth,
    ensureSession,
    setMainAction,
    clearMainAction,
    triggerMainAction,
  };
});