/**
 * Minimal JSONPath implementation (a practical subset, fully local).
 *
 * Supported syntax:
 *   $              root (required)
 *   .key / ['key'] child member
 *   ..key          recursive descent (all descendants with that key)
 *   [0] [-1]       array index (negative counts from the end)
 *   .*  [*]        wildcard: all members / all elements
 *   [0,2] ['a','b'] union of indexes or names
 *
 * Unsupported (and rejected with a clear error): filters ?(), slices [a:b],
 * script expressions. This keeps the engine dependency-free and testable.
 */

type PathToken =
  | { type: "child"; name: string }
  | { type: "recursive"; name: string }
  | { type: "multi"; items: (number | string)[] }
  | { type: "wildcard" };

export interface JsonPathResult {
  ok: boolean;
  /** All values matched, in document order. */
  values?: unknown[];
  error?: string;
}

function isObj(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

/** Quote-aware split of bracket contents on commas. */
function splitParts(inner: string): string[] {
  const parts: string[] = [];
  let cur = "";
  let quote: string | null = null;
  for (const ch of inner) {
    if (quote) {
      if (ch === quote) quote = null;
      else cur += ch;
    } else if (ch === "'" || ch === '"') {
      quote = ch;
    } else if (ch === ",") {
      parts.push(cur.trim());
      cur = "";
    } else {
      cur += ch;
    }
  }
  parts.push(cur.trim());
  return parts.filter((p) => p !== "");
}

function parseBracket(inner: string): PathToken {
  if (inner === "*") return { type: "wildcard" };
  const parts = splitParts(inner);
  if (parts.length === 0) throw new Error("empty-bracket");
  const items: (number | string)[] = parts.map((p) => {
    // Quoted strings are names; bare tokens must be numeric or plain names.
    const q = /^(['"])(.*)\1$/.exec(p);
    if (q) return q[2];
    if (/^-?\d+$/.test(p)) return Number(p);
    if (/^[\w$-]+$/.test(p)) return p;
    // Reject slices [a:b], filters [?(...)] and anything else unsupported.
    throw new Error("unsupported-selector");
  });
  return { type: "multi", items };
}

function tokenize(rest: string): PathToken[] {
  const tokens: PathToken[] = [];
  let i = 0;
  while (i < rest.length) {
    const c = rest[i];
    if (c === ".") {
      if (rest[i + 1] === ".") {
        i += 2;
        if (rest[i] === "*") {
          tokens.push({ type: "recursive", name: "*" });
          i += 1;
          continue;
        }
        if (rest[i] === "[") continue; // "..[" is legal JSONPath
        const m = /^[\w$-]+/.exec(rest.slice(i));
        if (!m) throw new Error("invalid-path");
        tokens.push({ type: "recursive", name: m[0] });
        i += m[0].length;
      } else {
        i += 1;
        if (rest[i] === "[") continue; // ".[" is legal JSONPath
        if (rest[i] === undefined) throw new Error("invalid-path");
        if (rest[i] === "*") {
          tokens.push({ type: "wildcard" });
          i += 1;
          continue;
        }
        const m = /^[\w$-]+/.exec(rest.slice(i));
        if (!m) throw new Error("invalid-path");
        tokens.push({ type: "child", name: m[0] });
        i += m[0].length;
      }
    } else if (c === "[") {
      const close = rest.indexOf("]", i);
      if (close < 0) throw new Error("invalid-path");
      tokens.push(parseBracket(rest.slice(i + 1, close).trim()));
      i = close + 1;
    } else {
      throw new Error("invalid-path");
    }
  }
  return tokens;
}

function collectDescendants(value: unknown, out: unknown[]): void {
  if (Array.isArray(value)) {
    for (const v of value) {
      out.push(v);
      collectDescendants(v, out);
    }
  } else if (isObj(value)) {
    for (const v of Object.values(value)) {
      out.push(v);
      collectDescendants(v, out);
    }
  }
}

export function queryJsonPath(root: unknown, path: string): JsonPathResult {
  const trimmed = path.trim();
  if (!trimmed) return { ok: false, error: "empty" };
  if (!trimmed.startsWith("$")) return { ok: false, error: "missing-root" };

  let tokens: PathToken[];
  try {
    tokens = tokenize(trimmed.slice(1));
  } catch {
    return { ok: false, error: "invalid-path" };
  }

  let current: unknown[] = [root];
  for (const token of tokens) {
    const next: unknown[] = [];
    for (const value of current) {
      switch (token.type) {
        case "child": {
          if (isObj(value) && token.name in value) next.push(value[token.name]);
          break;
        }
        case "recursive": {
          const descendants: unknown[] = [];
          collectDescendants(value, descendants);
          for (const d of descendants) {
            if (token.name === "*") next.push(d);
            else if (isObj(d) && token.name in d) next.push(d[token.name]);
          }
          break;
        }
        case "multi": {
          if (Array.isArray(value)) {
            for (const item of token.items) {
              if (typeof item !== "number") continue;
              const idx = item < 0 ? value.length + item : item;
              if (idx >= 0 && idx < value.length) next.push(value[idx]);
            }
          } else if (isObj(value)) {
            for (const item of token.items) {
              if (typeof item === "string" && item in value) next.push(value[item]);
            }
          }
          break;
        }
        case "wildcard": {
          if (Array.isArray(value)) next.push(...value);
          else if (isObj(value)) next.push(...Object.values(value));
          break;
        }
      }
    }
    current = next;
  }
  return { ok: true, values: current };
}

/** Render a matched value for display (scalars plain, structures as JSON). */
export function formatPathValue(v: unknown): string {
  if (typeof v === "string") return v;
  if (v === null) return "null";
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}