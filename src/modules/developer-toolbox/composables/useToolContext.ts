import { onBeforeUnmount } from "vue";
import { useToolboxTabsStore } from "@/stores/toolboxTabs";
import { loadHistory, recordHistoryEntry, saveHistory } from "../utils/storage";

/**
 * Per-tool-instance context inside the multi-tab workspace.
 * - session(): reactive state scoped to the current tab (in-memory only).
 * - registerMainAction(): hook the tool's primary action to Ctrl+Enter.
 * - record(): append a metadata-only entry to the processing history.
 *
 * Must be called synchronously in the tool component's setup — the tab id is
 * captured from the store at mount time, when the tab being rendered is active.
 */
export function useToolContext() {
  const store = useToolboxTabsStore();
  const tabId = store.activeTabId ?? "__detached__";

  function session<T extends object>(defaults: T): T {
    return store.ensureSession(tabId, defaults as Record<string, unknown>) as T;
  }

  function registerMainAction(fn: () => void): void {
    store.setMainAction(tabId, fn);
    onBeforeUnmount(() => store.clearMainAction(tabId, fn));
  }

  function record(toolId: string, action: string, size = 0): void {
    saveHistory(recordHistoryEntry(loadHistory(), toolId, action, size));
  }

  return { tabId, session, registerMainAction, record };
}