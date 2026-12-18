import { describe, expect, it } from "vitest";
import { decodeBase64, encodeBase64, encodeBytesBase64 } from "./base64Utils";

describe("encodeBase64", () => {
  it("encodes ASCII correctly", () => {
    expect(encodeBase64("Hello").output).toBe("SGVsbG8=");
  });

  it("handles Chinese characters correctly (UTF-8 aware)", () => {
    const result = encodeBase64("开发者工具箱");
    expect(result.ok).toBe(true);
    // decode must round-trip the original Chinese text
    expect(decodeBase64(result.output).output).toBe("开发者工具箱");
  });

  it("produces URL-safe output when requested", () => {
    const standard = encodeBase64("???><?", false).output;
    const urlSafe = encodeBase64("???><?", true).output;
    expect(standard).toMatch(/[+/=]/);
    expect(urlSafe).not.toMatch(/[+/=]/);
    expect(urlSafe).not.toContain("-");
  });

  it("accepts URL-safe characters and missing padding", () => {
    // 🚀 encodes to "8J+agA==" (standard) / "8J-agA" (URL-safe, padding stripped)
    expect(encodeBase64("🚀", true).output).toBe("8J-agA");
    expect(decodeBase64("8J-agA").output).toBe("🚀");
    expect(decodeBase64("8J+agA==").output).toBe("🚀");
  });

  it("returns empty output for empty input", () => {
    expect(encodeBase64("")).toEqual({ ok: true, output: "" });
  });
});

describe("decodeBase64", () => {
  it("decodes UTF-8 multibyte content", () => {
    // "中文" in UTF-8 -> base64
    expect(decodeBase64("5Lit5paH").output).toBe("中文");
  });


  it("strips whitespace and data URI prefixes", () => {
    expect(decodeBase64("5Lit\n5paH").output).toBe("中文");
    expect(decodeBase64("data:text/plain;base64,SGVsbG8=").output).toBe("Hello");
  });

  it("rejects invalid base64 input", () => {
    expect(decodeBase64("!!!!").ok).toBe(false);
    expect(decodeBase64("ab@cd").ok).toBe(false);
  });

  it("rejects impossible lengths (mod 4 == 1)", () => {
    expect(decodeBase64("abcde").ok).toBe(false);
  });

  it("round-trips arbitrary unicode", () => {
    const s = "emoji 🚀 and 中文 mix";
    expect(decodeBase64(encodeBase64(s).output).output).toBe(s);
  });
});
describe("encodeBytesBase64 (file mode)", () => {
  it("encodes raw bytes with standard vectors", () => {
    // "hi!" as bytes [104,105,33]
    expect(encodeBytesBase64(new Uint8Array([104, 105, 33])).output).toBe("aGkh");
    // Non-UTF-8 bytes must NOT go through any text interpretation
    expect(encodeBytesBase64(new Uint8Array([0, 1, 254, 255])).output).toBe("AAH+/w==");
  });

  it("supports URL-safe output for binary bytes", () => {
    // [251,239,190] -> "++++" ; [255,255,251] -> "///7"
    expect(encodeBytesBase64(new Uint8Array([251, 239, 190])).output).toBe("++++");
    expect(encodeBytesBase64(new Uint8Array([251, 239, 190]), true).output).toBe("----");
    expect(encodeBytesBase64(new Uint8Array([255, 255, 251]), true).output).toBe("___7");
  });

  it("returns empty output for empty bytes", () => {
    expect(encodeBytesBase64(new Uint8Array([]))).toEqual({ ok: true, output: "" });
  });

  it("handles large byte arrays without stack overflow", () => {
    const bytes = new Uint8Array(150000).fill(65); // 150k × 'A'
    const result = encodeBytesBase64(bytes);
    expect(result.ok).toBe(true);
    // 3 bytes -> 4 chars: 150000 bytes -> exactly 200000 chars
    expect(result.output.length).toBe(200000);
    // spot-check: "A" = 01000001 repeated → "QUFB" pattern for aligned triples
    expect(result.output.startsWith("QUFB")).toBe(true);
    expect(result.output.endsWith("QUFB")).toBe(true);
  });
});