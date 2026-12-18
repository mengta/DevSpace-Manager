import { describe, expect, it } from "vitest";
import { extractTimeField, parseJwt } from "./jwtUtils";

/** Helper: build a JWT from JS objects (matches the tool's own decode path).
 *  UTF-8 safe: btoa alone cannot handle non-Latin1 characters. */
function makeJwt(header: object, payload: object, signature = "sig"): string {
  const enc = (obj: object) => {
    const bytes = new TextEncoder().encode(JSON.stringify(obj));
    let binary = "";
    bytes.forEach((b) => (binary += String.fromCharCode(b)));
    return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  };
  return `${enc(header)}.${enc(payload)}.${signature}`;
}

describe("parseJwt", () => {
  it("parses header, payload and signature", () => {
    const token = makeJwt({ alg: "HS256", typ: "JWT" }, { sub: "123", iss: "devspace" });
    const result = parseJwt(token);
    expect(result.ok).toBe(true);
    expect(result.header?.alg).toBe("HS256");
    expect(result.payload?.sub).toBe("123");
    expect(result.payload?.iss).toBe("devspace");
    expect(result.signatureRaw).toBe("sig");
  });

  it("decodes unicode payload claims", () => {
    const token = makeJwt({ alg: "HS256" }, { name: "开发者 工具箱" });
    const result = parseJwt(token);
    expect(result.ok).toBe(true);
    expect(result.payload?.name).toBe("开发者 工具箱");
  });

  it("accepts a Bearer prefix", () => {
    const result = parseJwt(`Bearer ${makeJwt({}, { a: 1 })}`);
    expect(result.ok).toBe(true);
  });

  it("rejects a two-segment token", () => {
    expect(parseJwt("abc.def").ok).toBe(false);
  });

  it("rejects a token with four segments", () => {
    expect(parseJwt("a.b.c.d").ok).toBe(false);
  });

  it("rejects empty input", () => {
    expect(parseJwt("").ok).toBe(false);
    expect(parseJwt("   ").ok).toBe(false);
  });

  it("rejects a payload that is not JSON", () => {
    const bad = `${btoa("{}")}.${btoa("not-json")}.${btoa("x")}`;
    expect(parseJwt(bad).ok).toBe(false);
  });
});

describe("extractTimeField", () => {
  it("converts exp seconds to a date and detects expiry", () => {
    const past = extractTimeField({ exp: 1000000000 }, "exp"); // 2001 — long expired
    expect(past.date).not.toBeNull();
    expect(past.expired).toBe(true);
  });

  it("marks a future exp as not expired", () => {
    const future = extractTimeField({ exp: 4000000000 }, "exp");
    expect(future.expired).toBe(false);
  });

  it("returns null for missing or non-numeric claims", () => {
    expect(extractTimeField({}, "iat").date).toBeNull();
    expect(extractTimeField({ iat: "x" } as unknown as { iat?: number }, "iat").date).toBeNull();
  });
});