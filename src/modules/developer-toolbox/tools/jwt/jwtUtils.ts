/**
 * JWT parsing utilities.
 * DECODE ONLY — signature is NOT verified. No token is ever logged or stored.
 */

export interface JwtClaims {
  exp?: number;
  iat?: number;
  nbf?: number;
  iss?: string;
  sub?: string;
  aud?: unknown;
  [key: string]: unknown;
}

export interface JwtParseResult {
  ok: boolean;
  header?: Record<string, unknown>;
  payload?: JwtClaims;
  signatureRaw?: string;
  error?: string;
}

function base64UrlDecode(segment: string): string {
  let s = segment.replace(/-/g, "+").replace(/_/g, "/");
  const pad = s.length % 4;
  if (pad === 2) s += "==";
  else if (pad === 3) s += "=";
  else if (pad === 1) throw new Error("invalid-length");
  const bytes = Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}

export function parseJwt(token: string): JwtParseResult {
  const trimmed = token.trim();
  if (!trimmed) return { ok: false, error: "empty" };
  // Accept an optional "Bearer " prefix.
  const raw = trimmed.replace(/^Bearer\s+/i, "");
  const parts = raw.split(".");
  if (parts.length !== 3) {
    return { ok: false, error: "invalid-structure" };
  }
  const [headSeg, payloadSeg, sigSeg] = parts;
  try {
    const header = JSON.parse(base64UrlDecode(headSeg)) as Record<string, unknown>;
    const payload = JSON.parse(base64UrlDecode(payloadSeg)) as JwtClaims;
    if (typeof header !== "object" || header === null || typeof payload !== "object" || payload === null) {
      return { ok: false, error: "invalid-json" };
    }
    return { ok: true, header, payload, signatureRaw: sigSeg };
  } catch {
    return { ok: false, error: "invalid-json" };
  }
}

export interface JwtTimeField {
  key: "exp" | "iat" | "nbf";
  date: Date | null;
  expired: boolean | null;
}

export function extractTimeField(payload: JwtClaims, key: "exp" | "iat" | "nbf"): JwtTimeField {
  const raw = payload[key];
  if (typeof raw !== "number" || !Number.isFinite(raw)) {
    return { key, date: null, expired: null };
  }
  // NumericDate: seconds since epoch (may contain fractional seconds).
  const date = new Date(raw * 1000);
  const expired = key === "exp" ? date.getTime() < Date.now() : null;
  return { key, date, expired };
}
// ---- Re-encoding (payload edit → new token) -------------------------------
// Note: the signature of an edited token is no longer valid — it is carried
// over verbatim (or emptied) so the user can hand the token to a signer.

function base64UrlEncode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

export interface JwtBuildResult {
  ok: boolean;
  token?: string;
  error?: "invalid-header-json" | "invalid-payload-json";
}

/** Re-encode header/payload JSON into a token, keeping the given signature. */
export function buildJwt(headerJson: string, payloadJson: string, signature: string): JwtBuildResult {
  let header: unknown;
  let payload: unknown;
  try {
    header = JSON.parse(headerJson);
  } catch {
    return { ok: false, error: "invalid-header-json" };
  }
  try {
    payload = JSON.parse(payloadJson);
  } catch {
    return { ok: false, error: "invalid-payload-json" };
  }
  if (header === null || typeof header !== "object" || Array.isArray(header)) {
    return { ok: false, error: "invalid-header-json" };
  }
  if (payload === null || typeof payload !== "object" || Array.isArray(payload)) {
    return { ok: false, error: "invalid-payload-json" };
  }
  const token = [
    base64UrlEncode(JSON.stringify(header)),
    base64UrlEncode(JSON.stringify(payload)),
    signature.trim(),
  ].join(".");
  return { ok: true, token };
}