/**
 * Base64 encode/decode with correct UTF-8 handling.
 * btoa/atob only understand Latin1 — we go through TextEncoder/TextDecoder.
 */

export interface CodecResult {
  ok: boolean;
  output: string;
  error?: string;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunkSize = 0x8000; // avoid stack overflow with large inputs
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

function base64ToBytes(b64: string): Uint8Array {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

/** Normalize: strip whitespace, map URL-safe chars, fix missing padding. */
function normalizeBase64(input: string): string {
  let s = input.replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/");
  // Strip data URI / RFC 4648 prefix if pasted whole.
  const dataUri = s.match(/^data:[^;]*;base64,(.*)$/i);
  if (dataUri) s = dataUri[1];
  const pad = s.length % 4;
  if (pad === 2) s += "==";
  else if (pad === 3) s += "=";
  else if (pad === 1) throw new Error("invalid-length");
  return s;
}

function finishEncode(bytes: Uint8Array, urlSafe: boolean): CodecResult {
  try {
    let out = bytesToBase64(bytes);
    if (urlSafe) {
      out = out.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
    }
    return { ok: true, output: out };
  } catch (err) {
    return { ok: false, output: "", error: err instanceof Error ? err.message : String(err) };
  }
}

export function encodeBase64(input: string, urlSafe: boolean = false): CodecResult {
  if (!input) return { ok: true, output: "" };
  const bytes = new TextEncoder().encode(input);
  return finishEncode(bytes, urlSafe);
}

/** Encode raw bytes (e.g. a selected file) — no UTF-8 text interpretation. */
export function encodeBytesBase64(bytes: Uint8Array, urlSafe: boolean = false): CodecResult {
  if (bytes.length === 0) return { ok: true, output: "" };
  return finishEncode(bytes, urlSafe);
}

export function decodeBase64(input: string): CodecResult {
  if (!input.trim()) return { ok: true, output: "" };
  try {
    const normalized = normalizeBase64(input);
    const bytes = base64ToBytes(normalized);
    const decoded = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return { ok: true, output: decoded };
  } catch {
    return { ok: false, output: "", error: "invalid-base64" };
  }
}
/** Decode to raw bytes — for binary payloads (images, archives, any file). */
export function decodeBase64Bytes(input: string): { ok: boolean; bytes?: Uint8Array; error?: string } {
  if (!input.trim()) return { ok: true, bytes: new Uint8Array(0) };
  try {
    return { ok: true, bytes: base64ToBytes(normalizeBase64(input)) };
  } catch {
    return { ok: false, error: "invalid-base64" };
  }
}

/** Build a `data:<mime>;base64,...` URI from raw bytes. */
export function encodeDataUri(bytes: Uint8Array, mime: string): string {
  return `data:${mime};base64,${encodeBytesBase64(bytes).output}`;
}