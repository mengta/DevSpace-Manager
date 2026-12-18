/**
 * Data URI parsing helpers for the Base64 tool.
 * Detection is purely local — file bytes never leave the process.
 */

export interface ParsedDataUri {
  ok: boolean;
  mime?: string;
  /** Present only for base64 payloads; utf8 data URIs are not decoded here. */
  base64?: string;
  error?: string;
}

/** Parse "data:[mime][;base64],payload". */
export function parseDataUri(input: string): ParsedDataUri {
  const m = input.trim().match(/^data:([^;,]*)(;base64)?,([\s\S]*)$/i);
  if (!m) return { ok: false, error: "not-a-data-uri" };
  const mime = m[1] || "text/plain";
  if (m[2]) return { ok: true, mime, base64: m[3] };
  return { ok: true, mime };
}

/** Magic-number sniffing for common image formats. */
export function sniffImageMime(bytes: Uint8Array): string | null {
  if (bytes.length >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47) {
    return "image/png";
  }
  if (bytes.length >= 3 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) {
    return "image/jpeg";
  }
  if (bytes.length >= 4 && bytes[0] === 0x47 && bytes[1] === 0x49 && bytes[2] === 0x46 && bytes[3] === 0x38) {
    return "image/gif";
  }
  if (bytes.length >= 12 && bytes[0] === 0x52 && bytes[1] === 0x49 && bytes[2] === 0x46 && bytes[3] === 0x46 && bytes[8] === 0x57 && bytes[9] === 0x45 && bytes[10] === 0x42 && bytes[11] === 0x50) {
    return "image/webp";
  }
  if (bytes.length >= 2 && bytes[0] === 0x42 && bytes[1] === 0x4d) {
    return "image/bmp";
  }
  // SVG has no magic number; check the text form.
  if (bytes.length >= 5 && bytes.length < 2 * 1024 * 1024) {
    try {
      const head = new TextDecoder("utf-8", { fatal: false }).decode(bytes.subarray(0, 256)).trim().toLowerCase();
      if (head.startsWith("<svg") || head.startsWith("<?xml")) {
        if (head.includes("<svg")) return "image/svg+xml";
      }
    } catch {
      /* not text */
    }
  }
  return null;
}

export function isImageMime(mime: string | undefined): boolean {
  return !!mime && mime.startsWith("image/");
}