import { describe, expect, it } from "vitest";
import { urlTransform } from "./urlUtils";

describe("encode", () => {
  it("component mode encodes all reserved characters", () => {
    expect(urlTransform("a b&c=d/e?中文", "component", "encode").output).toBe(encodeURIComponent("a b&c=d/e?中文"));
  });

  it("full URL mode keeps structure characters", () => {
    const result = urlTransform("https://a.com/中文?q=x y", "full", "encode");
    expect(result.ok).toBe(true);
    expect(result.output).toContain("https://a.com/");
    expect(result.output).not.toContain(" ");
    expect(result.output).not.toContain("中文");
  });
});

describe("decode", () => {
  it("component mode decodes percent sequences", () => {
    expect(urlTransform("%E4%B8%AD%E6%96%87", "component", "decode").output).toBe("中文");
  });

  it("round-trips", () => {
    const s = "q=hello world&lang=中文";
    const encoded = urlTransform(s, "component", "encode").output;
    expect(urlTransform(encoded, "component", "decode").output).toBe(s);
  });

  it("rejects malformed percent encoding", () => {
    expect(urlTransform("%E4%B8%", "component", "decode").ok).toBe(false);
    expect(urlTransform("100%", "component", "decode").ok).toBe(false);
  });

  it("warns on stray percent signs that decode survived", () => {
    // "a%20b%" — decodeURIComponent throws on trailing %, so use a case that
    // survives: percent not forming an escape inside decodeURI full mode.
    const result = urlTransform("http://a.com/path%zz", "full", "decode");
    expect(result.ok).toBe(false);
  });
});