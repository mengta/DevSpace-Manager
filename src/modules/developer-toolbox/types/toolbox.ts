import type { Component } from "vue";

/** Tool categories. Names are resolved via i18n keys `tb.cat.<id>`. */
export type ToolCategoryId = "format" | "encode" | "parse" | "time" | "text";

/** Declared per-tool keyboard shortcut (metadata for help/palette display). */
export interface ToolShortcut {
  /** Human readable combo, e.g. "Ctrl+Enter". */
  keys: string;
  /** i18n key describing what the shortcut does. */
  actionKey: string;
}

export interface ToolboxTool {
  /** Stable id, also used in the URL: /toolbox/<id> */
  id: string;
  /** i18n key for the display name, e.g. `tb.tools.json.name` */
  nameKey: string;
  /** i18n key for the short description, e.g. `tb.tools.json.desc` */
  descKey: string;
  category: ToolCategoryId;
  /** Search keywords, both Chinese and English. */
  keywords: string[];
  /** Icon name rendered by ToolIcon.vue */
  icon: string;
  /** Lazy loader: import() of an SFC module — resolves to `{ default: Component }`. */
  component: () => Promise<{ default: Component }>;
  /** Action ids the tool supports (drives palette hints and tests). */
  supportedActions?: string[];
  /** Declared shortcuts. Ctrl+Enter (primary action) is registered by each tool via useToolContext. */
  shortcuts?: ToolShortcut[];
  /** Whether the tool can be favorited (default true). */
  favoriteSupport?: boolean;
  /** Whether tool actions are recorded in the processing history (default true). */
  historySupport?: boolean;
}

export interface ToolboxCategory {
  id: ToolCategoryId;
  /** i18n key, e.g. `tb.cat.format` */
  nameKey: string;
}

export interface RecentToolEntry {
  id: string;
  ts: number;
}