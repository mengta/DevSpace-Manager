import { describe, expect, it } from "vitest";
import { escapeJsonString, formatJson, minifyJson, parseJson, unescapeJsonString } from "./jsonUtils";

describe("formatJson", () => {
  it("formats compact JSON with 2-space indent", () => {
    const result = formatJson('{"a":1,"b":[2,3]}');
    expect(result.ok).toBe(true);
    expect(result.output).toBe('{\n  "a": 1,\n  "b": [\n    2,\n    3\n  ]\n}');
  });

  it("minifies pretty JSON", () => {
    const result = minifyJson('{\n  "a": 1\n}');
    expect(result.ok).toBe(true);
    expect(result.output).toBe('{"a":1}');
  });

  it("preserves unicode content", () => {
    const result = formatJson('{"名称":"开发者工具箱"}');
    expect(result.ok).toBe(true);
    expect(JSON.parse(result.output)["名称"]).toBe("开发者工具箱");
  });

  it("reports line and column for a mid-document error", () => {
    const input = '{\n  "a": 1,\n  "b": oops\n}';
    const result = formatJson(input);
    expect(result.ok).toBe(false);
    // "oops" starts at line 3, column 8
    expect(result.error?.line).toBe(3);
    expect(result.error?.column).toBe(8);
  });

  it("reports position for an error on the first line", () => {
    const result = formatJson('{"a":1,}');
    expect(result.ok).toBe(false);
    expect(result.error?.line).toBe(1);
    expect(result.error?.column).toBe(8);
  });
});

describe("parseJson", () => {
  it("rejects empty input as a syntax error", () => {
    expect(parseJson("").ok).toBe(false);
  });

  it("accepts scalar values", () => {
    expect(parseJson("42")).toEqual({ ok: true, value: 42 });
    expect(parseJson("null")).toEqual({ ok: true, value: null });
  });
});

describe("escapeJsonString / unescapeJsonString", () => {
  it("escapes quotes, backslashes and control chars without outer quotes", () => {
    expect(escapeJsonString('a"b\\c\nd\te')).toBe('a\\"b\\\\c\\nd\\te');
  });

  it("round-trips unicode", () => {
    const s = "中文内容 with \"quotes\"";
    expect(unescapeJsonString(escapeJsonString(s))).toEqual({ ok: true, value: s });
  });

  it("rejects invalid escape sequences", () => {
    expect(unescapeJsonString("\\q").ok).toBe(false);
  });
});