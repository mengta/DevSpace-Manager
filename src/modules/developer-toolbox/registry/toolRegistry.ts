
import type { ToolboxCategory, ToolboxTool } from "../types/toolbox";

/**
 * Single source of truth for the Developer Toolbox.
 * Adding a new tool = create a tool module + one entry here.
 * The toolbox home page renders purely from this registry.
 */

/** Shared shortcut declarations (metadata shown in palette/help). */
const RUN_SHORTCUT = [{ keys: "Ctrl+Enter", actionKey: "tb.shortcut.primary" }];

export const TOOL_CATEGORIES: ToolboxCategory[] = [
  { id: "format", nameKey: "tb.cat.format" },
  { id: "encode", nameKey: "tb.cat.encode" },
  { id: "parse", nameKey: "tb.cat.parse" },
  { id: "time", nameKey: "tb.cat.time" },
  { id: "text", nameKey: "tb.cat.text" },
];

const tools: ToolboxTool[] = [
  {
    id: "json-formatter",
    nameKey: "tb.tools.json.name",
    descKey: "tb.tools.json.desc",
    category: "format",
    keywords: ["json", "format", "formatter", "pretty", "minify", "validate", "格式化", "压缩", "校验", "校驗"],
    icon: "json",
    component: () => import("../tools/json/JsonTool.vue"),
    supportedActions: ["format", "minify", "validate", "tree", "table", "jsonpath", "diff"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "xml-formatter",
    nameKey: "tb.tools.xml.name",
    descKey: "tb.tools.xml.desc",
    category: "format",
    keywords: ["xml", "format", "pretty", "minify", "validate", "格式化", "压缩", "校验"],
    icon: "xml",
    component: () => import("../tools/xml/XmlTool.vue"),
    supportedActions: ["format", "minify", "validate", "tree", "xpath", "to-json", "from-json"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "text-diff",
    nameKey: "tb.tools.diff.name",
    descKey: "tb.tools.diff.desc",
    category: "format",
    keywords: ["diff", "compare", "text", "对比", "比较", "差异"],
    icon: "diff",
    component: () => import("../tools/diff/DiffTool.vue"),
    supportedActions: ["diff"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "base64",
    nameKey: "tb.tools.base64.name",
    descKey: "tb.tools.base64.desc",
    category: "encode",
    keywords: ["base64", "encode", "decode", "编码", "解码", "编码解码"],
    icon: "base64",
    component: () => import("../tools/base64/Base64Tool.vue"),
    supportedActions: ["encode", "decode", "file-encode", "file-download", "data-uri"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "url-codec",
    nameKey: "tb.tools.url.name",
    descKey: "tb.tools.url.desc",
    category: "encode",
    keywords: ["url", "encode", "decode", "percent", "编码", "解码", "转义"],
    icon: "url",
    component: () => import("../tools/url/UrlTool.vue"),
    supportedActions: ["encode", "decode"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "escape",
    nameKey: "tb.tools.escape.name",
    descKey: "tb.tools.escape.desc",
    category: "encode",
    keywords: ["escape", "unescape", "html", "entity", "xml", "json string", "转义", "反转义", "实体"],
    icon: "escape",
    component: () => import("../tools/escape/EscapeTool.vue"),
    supportedActions: ["encode", "decode"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "jwt-parser",
    nameKey: "tb.tools.jwt.name",
    descKey: "tb.tools.jwt.desc",
    category: "parse",
    keywords: ["jwt", "token", "claims", "exp", "payload", "解析"],
    icon: "jwt",
    component: () => import("../tools/jwt/JwtTool.vue"),
    supportedActions: ["parse", "edit-payload"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "timestamp-converter",
    nameKey: "tb.tools.timestamp.name",
    descKey: "tb.tools.timestamp.desc",
    category: "time",
    keywords: ["timestamp", "unix", "epoch", "iso", "timezone", "时间戳", "时间", "时区", "日期"],
    icon: "time",
    component: () => import("../tools/timestamp/TimestampTool.vue"),
    supportedActions: ["convert", "timezone", "now"],
    shortcuts: RUN_SHORTCUT,
  },
  {
    id: "find-replace",
    nameKey: "tb.tools.replace.name",
    descKey: "tb.tools.replace.desc",
    category: "text",
    keywords: ["find", "replace", "regex", "search", "dedupe", "sort", "stats", "查找", "替换", "正则", "搜索", "去重", "排序", "统计"],
    icon: "replace",
    component: () => import("../tools/text/TextTool.vue"),
    supportedActions: ["find", "replace", "dedupe", "sort", "stats"],
    shortcuts: RUN_SHORTCUT,
  },
];

export function getAllTools(): ToolboxTool[] {
  return tools;
}

export function getToolById(id: string): ToolboxTool | undefined {
  return tools.find((t) => t.id === id);
}

export function getToolsByCategory(categoryId: string): ToolboxTool[] {
  return tools.filter((t) => t.category === categoryId);
}

/** Case-insensitive search over name keys, keywords and localized names. */
export function searchTools(
  query: string,
  resolveName: (t: ToolboxTool) => string
): ToolboxTool[] {
  const q = query.trim().toLowerCase();
  if (!q) return tools;
  return tools.filter((t) => {
    const haystack = [t.id, t.nameKey, resolveName(t), ...t.keywords].join(" ").toLowerCase();
    return q.split(/\s+/).every((part) => haystack.includes(part));
  });
}