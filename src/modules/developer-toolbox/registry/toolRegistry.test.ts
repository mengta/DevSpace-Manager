import { describe, expect, it } from "vitest";
import { getAllTools, getToolById, getToolsByCategory, searchTools } from "./toolRegistry";

function zhName(t: { nameKey: string }): string {
  // resolveName in the app uses the i18n table; here the Chinese fallback is the key itself,
  // so simulate with a small lookup matching the registry's zh labels.
  const map: Record<string, string> = {
    "tb.tools.json.name": "JSON 格式化",
    "tb.tools.xml.name": "XML 格式化",
    "tb.tools.diff.name": "文本对比",
    "tb.tools.base64.name": "Base64",
    "tb.tools.url.name": "URL 编解码",
    "tb.tools.escape.name": "转义 / 反转义",
    "tb.tools.jwt.name": "JWT 解析",
    "tb.tools.timestamp.name": "时间戳转换",
    "tb.tools.replace.name": "查找替换",
  };
  return map[t.nameKey] ?? t.nameKey;
}

describe("registry integrity", () => {
  it("contains 9 tools across 5 categories", () => {
    expect(getAllTools().length).toBe(9);
    const categories = new Set(getAllTools().map((t) => t.category));
    expect(categories.size).toBe(5);
  });

  it("every tool declares supported actions, shortcuts and UX flags", () => {
    for (const tool of getAllTools()) {
      expect(tool.supportedActions?.length ?? 0, tool.id).toBeGreaterThan(0);
      expect(tool.shortcuts?.length ?? 0, tool.id).toBeGreaterThan(0);
      expect(tool.shortcuts!.some((s) => s.keys === "Ctrl+Enter"), tool.id).toBe(true);
      expect(tool.favoriteSupport ?? true, tool.id).toBe(true);
      expect(tool.historySupport ?? true, tool.id).toBe(true);
    }
  });

  it("uses unique tool ids in kebab-case", () => {
    const ids = getAllTools().map((t) => t.id);
    expect(new Set(ids).size).toBe(ids.length);
    ids.forEach((id) => expect(id).toMatch(/^[a-z0-9-]+$/));
  });

  it("resolves tools by id", () => {
    expect(getToolById("json-formatter")?.icon).toBe("json");
    expect(getToolById("missing")).toBeUndefined();
  });

  it("every tool component() resolves to a module with a default export", async () => {
    // Regression: passing the module namespace itself (instead of `.default`)
    // to <component :is> renders a BLANK detail page.
    for (const tool of getAllTools()) {
      const mod = await tool.component();
      expect(mod, `${tool.id}: module must resolve`).toBeDefined();
      expect(mod.default, `${tool.id}: module.default must be a component`).toBeTruthy();
    }
  });

  it("filters by category", () => {
    expect(getToolsByCategory("encode").map((t) => t.id)).toEqual([
      "base64",
      "url-codec",
      "escape",
    ]);
  });
});

describe("searchTools", () => {
  it("returns everything for an empty query", () => {
    expect(searchTools("", zhName).length).toBe(9);
  });

  it("matches English keywords (json, base64, jwt, timestamp, escape, xml)", () => {
    expect(searchTools("json", zhName).map((t) => t.id)).toContain("json-formatter");
    expect(searchTools("base64", zhName).map((t) => t.id)).toContain("base64");
    expect(searchTools("jwt", zhName).map((t) => t.id)).toContain("jwt-parser");
    expect(searchTools("timestamp", zhName).map((t) => t.id)).toContain("timestamp-converter");
    expect(searchTools("escape", zhName).map((t) => t.id)).toContain("escape");
    expect(searchTools("xml", zhName).map((t) => t.id)).toContain("xml-formatter");
  });

  it("matches Chinese keywords", () => {
    expect(searchTools("时间戳", zhName).map((t) => t.id)).toContain("timestamp-converter");
    expect(searchTools("转义", zhName).map((t) => t.id)).toContain("escape");
    expect(searchTools("查找", zhName).map((t) => t.id)).toContain("find-replace");
    expect(searchTools("格式化", zhName).map((t) => t.id)).toContain("json-formatter");
  });

  it("matches localized display names", () => {
    expect(searchTools("对比", zhName).map((t) => t.id)).toContain("text-diff");
  });

  it("requires every whitespace-separated term to match", () => {
    expect(searchTools("json format", zhName).map((t) => t.id)).toContain("json-formatter");
    expect(searchTools("json 不存在", zhName)).toEqual([]);
  });

  it("is case-insensitive", () => {
    expect(searchTools("JWT", zhName).map((t) => t.id)).toContain("jwt-parser");
    expect(searchTools("Base64", zhName).map((t) => t.id)).toContain("base64");
  });

  it("returns an empty list for unmatched queries", () => {
    expect(searchTools("zzz", zhName)).toEqual([]);
  });
});