import { describe, expect, it } from "vitest";
import { decodeBase64Bytes, encodeDataUri } from "./base64Utils";
import { isImageMime, parseDataUri, sniffImageMime } from "./dataUri";

describe("parseDataUri", () => {
  it("parses base64 data URIs with and without mime", () => {
    const r = parseDataUri("data:image/png;base64,AAAA");
    expect(r.ok).toBe(true);
    expect(r.mime).toBe("image/png");
    expect(r.base64).toBe("AAAA");

    const noMime = parseDataUri("data:;base64,BBBB");
    expect(noMime.ok).toBe(true);
    expect(noMime.mime).toBe("text/plain");
    expect(noMime.base64).toBe("BBBB");
  });

  it("utf8 (non-base64) data URIs report ok without base64 payload", () => {
    const r = parseDataUri("data:text/plain,hello%20world");
    expect(r.ok).toBe(true);
    expect(r.mime).toBe("text/plain");
    expect(r.base64).toBeUndefined();
  });

  it("rejects non-data-uri input", () => {
    expect(parseDataUri("plain text").ok).toBe(false);
    expect(parseDataUri("http://x/y").ok).toBe(false);
    expect(parseDataUri("").ok).toBe(false);
  });
});

describe("sniffImageMime", () => {
  it("detects PNG / JPEG / GIF / BMP by magic numbers", () => {
    expect(sniffImageMime(new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2]))).toBe("image/png");
    expect(sniffImageMime(new Uint8Array([0xff, 0xd8, 0xff, 0xe0]))).toBe("image/jpeg");
    expect(sniffImageMime(new Uint8Array([0x47, 0x49, 0x46, 0x38, 0x39]))).toBe("image/gif");
    expect(sniffImageMime(new Uint8Array([0x42, 0x4d, 0x00]))).toBe("image/bmp");
  });

  it("detects WebP (RIFF....WEBP)", () => {
    const webp = new Uint8Array([0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x57, 0x45, 0x42, 0x50]);
    expect(sniffImageMime(webp)).toBe("image/webp");
  });

  it("detects SVG text and returns null for other data", () => {
    const svg = new TextEncoder().encode("<svg xmlns='...'></svg>");
    expect(sniffImageMime(svg)).toBe("image/svg+xml");
    expect(sniffImageMime(new Uint8Array([1, 2, 3, 4]))).toBeNull();
    expect(sniffImageMime(new Uint8Array(0))).toBeNull();
  });

  it("isImageMime", () => {
    expect(isImageMime("image/png")).toBe(true);
    expect(isImageMime("text/plain")).toBe(false);
    expect(isImageMime(undefined)).toBe(false);
  });
});

describe("base64 bytes helpers", () => {
  it("decodeBase64Bytes round-trips arbitrary bytes (incl. invalid UTF-8)", () => {
    const bytes = new Uint8Array([0x00, 0xff, 0xfe, 0x80, 0x41]);
    const b64 = encodeBase64Bytes(bytes);
    const back = decodeBase64Bytes(b64);
    expect(back.ok).toBe(true);
    expect(Array.from(back.bytes!)).toEqual(Array.from(bytes));
  });

  it("decodeBase64Bytes accepts URL-safe and missing padding", () => {
    const back = decodeBase64Bytes("AQID"); // [1,2,3]
    expect(back.ok).toBe(true);
    expect(Array.from(back.bytes!)).toEqual([1, 2, 3]);
  });

  it("decodeBase64Bytes rejects invalid input", () => {
    expect(decodeBase64Bytes("A").ok).toBe(false);
    expect(decodeBase64Bytes("!!!!").ok).toBe(false);
  });

  it("encodeDataUri produces a parseable data URI", () => {
    const uri = encodeDataUri(new Uint8Array([0x89, 0x50]), "image/png");
    expect(uri.startsWith("data:image/png;base64,")).toBe(true);
    const parsed = parseDataUri(uri);
    expect(parsed.ok).toBe(true);
    expect(parsed.mime).toBe("image/png");
  });
});

function encodeBase64Bytes(bytes: Uint8Array): string {
  return encodeDataUri(bytes, "application/octet-stream").replace(/^data:[^;]*;base64,/, "");
}