import { describe, expect, it } from "vitest";
import { escapeTransform } from "./escapeUtils";

describe("json mode", () => {
  it("escapes quotes, backslash, newline and tab", () => {
    expect(escapeTransform('a"b\\c\nd\te', "json", "encode").output).toBe('a\\"b\\\\c\\nd\\te');
  });

  it("unescapes back to the original", () => {
    const original = 'say "hi"\nline2\t中文';
    const escaped = escapeTransform(original, "json", "encode").output;
    expect(escapeTransform(escaped, "json", "decode")).toEqual({ ok: true, output: original });
  });

  it("rejects invalid escape sequences on decode", () => {
    expect(escapeTransform("\\q", "json", "decode").ok).toBe(false);
  });
});

describe("html mode", () => {
  it("encodes the five significant characters", () => {
    expect(escapeTransform(`<a href="x">&'</a>`, "html", "encode").output).toBe(
      "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
    );
  });

  it("decodes numeric and named entities", () => {
    expect(escapeTransform("&lt;div&gt;&amp;&#39;&quot;", "html", "decode").output).toBe(`<div>&'"`);
  });

  it("round-trips", () => {
    const s = `<b class="x">Tom & 'Jerry'</b>`;
    expect(escapeTransform(escapeTransform(s, "html", "encode").output, "html", "decode").output).toBe(s);
  });
});

describe("xml mode", () => {
  it("encodes with named entities", () => {
    expect(escapeTransform(`<n a="1">'&</n>`, "xml", "encode").output).toBe(
      "&lt;n a=&quot;1&quot;&gt;&apos;&amp;&lt;/n&gt;"
    );
  });

  it("decodes the five predefined entities", () => {
    expect(escapeTransform("&lt;&gt;&amp;&quot;&apos;", "xml", "decode").output).toBe(`<>&"'`);
  });

  it("rejects unknown entities", () => {
    expect(escapeTransform("&nbsp;", "xml", "decode").ok).toBe(false);
  });
});

describe("urlcomponent mode", () => {
  it("encodes Chinese characters", () => {
    expect(escapeTransform("中文", "urlcomponent", "encode").output).toBe(encodeURIComponent("中文"));
  });

  it("decodes percent sequences", () => {
    expect(escapeTransform("%E4%B8%AD%E6%96%87", "urlcomponent", "decode").output).toBe("中文");
  });

  it("rejects malformed percent encoding", () => {
    expect(escapeTransform("%ZZ", "urlcomponent", "decode").ok).toBe(false);
  });
});

describe("mode isolation", () => {
  it("escape rules are not mixed across modes", () => {
    const s = "a & b";
    // html and xml both escape &, but json/urlcomponent do not
    expect(escapeTransform(s, "json", "encode").output).toBe("a & b");
    expect(escapeTransform(s, "urlcomponent", "encode").output).toBe("a%20%26%20b");
    expect(escapeTransform(s, "html", "encode").output).toBe("a &amp; b");
  });
});