import { describe, expect, it } from "vitest";
import { buildJwt, parseJwt } from "./jwtUtils";

describe("buildJwt", () => {
  it("re-encodes header/payload into a parseable token", () => {
    const r = buildJwt(
      JSON.stringify({ alg: "HS256", typ: "JWT" }),
      JSON.stringify({ sub: "user-1", exp: 1900000000 }),
      "sig"
    );
    expect(r.ok).toBe(true);
    const parsed = parseJwt(r.token!);
    expect(parsed.ok).toBe(true);
    expect(parsed.payload?.sub).toBe("user-1");
    expect(parsed.signatureRaw).toBe("sig");
  });

  it("uses URL-safe base64 without padding", () => {
    const r = buildJwt("{}", '{"x":"äöü ü"}', "");
    expect(r.ok).toBe(true);
    expect(r.token).not.toMatch(/[+/=]/);
    const parsed = parseJwt(r.token!);
    expect(parsed.ok).toBe(true);
    expect((parsed.payload as Record<string, unknown>).x).toBe("äöü ü");
  });

  it("rejects invalid JSON with distinct errors", () => {
    expect(buildJwt("{", "{}", "")).toMatchObject({ ok: false, error: "invalid-header-json" });
    expect(buildJwt("{}", "{", "")).toMatchObject({ ok: false, error: "invalid-payload-json" });
  });

  it("rejects non-object header/payload", () => {
    expect(buildJwt("[]", "{}", "")).toMatchObject({ ok: false, error: "invalid-header-json" });
    expect(buildJwt("{}", "[1]", "")).toMatchObject({ ok: false, error: "invalid-payload-json" });
    expect(buildJwt("null", "{}", "")).toMatchObject({ ok: false, error: "invalid-header-json" });
  });

  it("round-trips the same payload through parse → build", () => {
    const token =
      "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkRldlNwYWNlIOeUqOaItyIsImlzcyI6ImRldnNwYWNlIiwiZXhwIjoxOTAwMDAwMDAwLCJpYXQiOjE2MDAwMDAwMDAsIm5iZiI6MTU5OTk5OTkwMH0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    const parsed = parseJwt(token);
    expect(parsed.ok).toBe(true);
    const rebuilt = buildJwt(
      JSON.stringify(parsed.header),
      JSON.stringify(parsed.payload),
      parsed.signatureRaw ?? ""
    );
    expect(rebuilt.ok).toBe(true);
    const reparsed = parseJwt(rebuilt.token!);
    expect(reparsed.ok).toBe(true);
    expect(reparsed.payload).toEqual(parsed.payload);
  });
});