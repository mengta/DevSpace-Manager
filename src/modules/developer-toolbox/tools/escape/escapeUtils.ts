/** Escape / unescape utilities for JSON strings, HTML entities, XML and URLs. */

export type EscapeMode = "json" | "html" | "xml" | "urlcomponent";
export type EscapeDirection = "encode" | "decode";

export interface EscapeResult {
  ok: boolean;
  output: string;
  error?: string;
}

// ---- JSON string escape ----------------------------------------------------

function encodeJson(s: string): EscapeResult {
  // JSON.stringify quotes the result; strip the surrounding quotes.
  return { ok: true, output: JSON.stringify(s).slice(1, -1) };
}

function decodeJson(s: string): EscapeResult {
  try {
    const parsed = JSON.parse(`"${s}"`);
    if (typeof parsed !== "string") return { ok: false, output: "", error: "not-a-string" };
    return { ok: true, output: parsed };
  } catch {
    return { ok: false, output: "", error: "invalid-json-escape" };
  }
}

// ---- HTML entity encode/decode ----------------------------------------------

const HTML_ENCODE_MAP: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&#39;",
  "`": "&#96;",
};

function encodeHtml(s: string): EscapeResult {
  return { ok: true, output: s.replace(/[&<>"'`]/g, (c) => HTML_ENCODE_MAP[c]) };
}

function decodeHtml(s: string): EscapeResult {
  // textarea content is inert: entities are decoded but tags are not parsed —
  // safe by construction (no script execution).
  const ta = document.createElement("textarea");
  ta.innerHTML = s;
  return { ok: true, output: ta.value };
}

// ---- XML --------------------------------------------------------------------

function encodeXml(s: string): EscapeResult {
  return {
    ok: true,
    output: s
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&apos;"),
  };
}

function decodeXml(s: string): EscapeResult {
  const map: Record<string, string> = {
    "&amp;": "&",
    "&lt;": "<",
    "&gt;": ">",
    "&quot;": '"',
    "&apos;": "'",
  };
  const out = s.replace(/&(amp|lt|gt|quot|apos);/g, (m) => map[m]);
  if (/&[^&\s]*;/.test(out)) {
    return { ok: false, output: out, error: "unknown-xml-entity" };
  }
  return { ok: true, output: out };
}

// ---- URL component -----------------------------------------------------------

function encodeUrlComponent(s: string): EscapeResult {
  return { ok: true, output: encodeURIComponent(s) };
}

function decodeUrlComponent(s: string): EscapeResult {
  try {
    return { ok: true, output: decodeURIComponent(s) };
  } catch {
    return { ok: false, output: "", error: "invalid-url-escape" };
  }
}

// ---- Dispatcher ---------------------------------------------------------------

export function escapeTransform(input: string, mode: EscapeMode, direction: EscapeDirection): EscapeResult {
  if (mode === "json") return direction === "encode" ? encodeJson(input) : decodeJson(input);
  if (mode === "html") return direction === "encode" ? encodeHtml(input) : decodeHtml(input);
  if (mode === "xml") return direction === "encode" ? encodeXml(input) : decodeXml(input);
  return direction === "encode" ? encodeUrlComponent(input) : decodeUrlComponent(input);
}