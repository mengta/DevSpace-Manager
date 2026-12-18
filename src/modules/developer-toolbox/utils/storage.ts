/**
 * localStorage-backed toolbox state: favorites, recently used, workspace tabs
 * and the processing history. Only tool IDs, timestamps and action names are
 * stored — never user input content (security requirement).
 */

const FAVORITES_KEY = "dsm-toolbox-favorites";
const RECENT_KEY = "dsm-toolbox-recent";
const RECENT_LIMIT = 6;
const TABS_KEY = "dsm-toolbox-tabs";
const CLOSED_KEY = "dsm-toolbox-closed-tabs";
const CLOSED_LIMIT = 10;
const HISTORY_KEY = "dsm-toolbox-history";
const HISTORY_LIMIT = 50;

export function loadFavorites(): string[] {
  try {
    const raw = localStorage.getItem(FAVORITES_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((v): v is string => typeof v === "string");
  } catch {
    return [];
  }
}

export function saveFavorites(ids: string[]): void {
  try {
    localStorage.setItem(FAVORITES_KEY, JSON.stringify(ids));
  } catch {
    /* storage unavailable — favorites become session-only */
  }
}

export function loadRecent(): { id: string; ts: number }[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (v): v is { id: string; ts: number } =>
          typeof v === "object" && v !== null && typeof (v as any).id === "string" && typeof (v as any).ts === "number"
      )
      .slice(0, RECENT_LIMIT);
  } catch {
    return [];
  }
}

export function saveRecent(entries: { id: string; ts: number }[]): void {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(entries.slice(0, RECENT_LIMIT)));
  } catch {
    /* ignore */
  }
}

/** Push a tool to the front of the recent list (dedup, capped). */
export function recordRecent(entries: { id: string; ts: number }[], id: string): { id: string; ts: number }[] {
  const next = [{ id, ts: Date.now() }, ...entries.filter((e) => e.id !== id)];
  return next.slice(0, RECENT_LIMIT);
}

// ---- Workspace tabs (ids only, never tool state/content) -------------------

export interface StoredToolTab {
  id: string;
  toolId: string;
}

function loadStoredTabs(key: string, limit: number): StoredToolTab[] {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (v): v is StoredToolTab =>
          typeof v === "object" && v !== null && typeof (v as any).id === "string" && typeof (v as any).toolId === "string"
      )
      .slice(0, limit);
  } catch {
    return [];
  }
}

function saveStoredTabs(key: string, tabs: StoredToolTab[], limit: number): void {
  try {
    localStorage.setItem(key, JSON.stringify(tabs.slice(0, limit)));
  } catch {
    /* ignore */
  }
}

export function loadToolTabs(): StoredToolTab[] {
  return loadStoredTabs(TABS_KEY, 20);
}

export function saveToolTabs(tabs: StoredToolTab[]): void {
  saveStoredTabs(TABS_KEY, tabs, 20);
}

export function loadClosedToolTabs(): StoredToolTab[] {
  return loadStoredTabs(CLOSED_KEY, CLOSED_LIMIT);
}

export function saveClosedToolTabs(tabs: StoredToolTab[]): void {
  saveStoredTabs(CLOSED_KEY, tabs, CLOSED_LIMIT);
}

// ---- Processing history (metadata only: toolId + action + size) ------------

export interface HistoryEntry {
  toolId: string;
  /** Action id, e.g. "format", "encode", "replace". */
  action: string;
  ts: number;
  /** Input size in characters/bytes — metadata only, never the content. */
  size: number;
}

export function loadHistory(): HistoryEntry[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (v): v is HistoryEntry =>
          typeof v === "object" &&
          v !== null &&
          typeof (v as any).toolId === "string" &&
          typeof (v as any).action === "string" &&
          typeof (v as any).ts === "number"
      )
      .slice(0, HISTORY_LIMIT);
  } catch {
    return [];
  }
}

/** Pure: prepend a new entry (dedup consecutive identical actions), capped. */
export function recordHistoryEntry(
  entries: HistoryEntry[],
  toolId: string,
  action: string,
  size: number
): HistoryEntry[] {
  const first = entries[0];
  if (first && first.toolId === toolId && first.action === action && Date.now() - first.ts < 1000) {
    return entries;
  }
  return [{ toolId, action, ts: Date.now(), size }, ...entries].slice(0, HISTORY_LIMIT);
}

export function saveHistory(entries: HistoryEntry[]): void {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(entries.slice(0, HISTORY_LIMIT)));
  } catch {
    /* ignore */
  }
}

export function clearHistory(): void {
  try {
    localStorage.removeItem(HISTORY_KEY);
  } catch {
    /* ignore */
  }
}