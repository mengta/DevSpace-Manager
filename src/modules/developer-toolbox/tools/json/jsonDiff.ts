/**
 * Structural JSON diff: compares two parsed values and reports per-path
 * add/remove/change entries. Object key order is ignored; array comparison
 * is index-based (positional).
 */

export interface JsonDiffEntry {
  path: string;
  op: "add" | "remove" | "change";
  from?: string;
  to?: string;
}

const MAX_ENTRIES = 500;

function isPlainObj(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

function fmt(v: unknown): string {
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

export function diffJsonValues(a: unknown, b: unknown): JsonDiffEntry[] {
  const out: JsonDiffEntry[] = [];
  walk(a, b, "$", out);
  return out;
}

function equalScalars(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  // NaN-safe / type-strict comparison via string form.
  return JSON.stringify(a) === JSON.stringify(b);
}

function walk(a: unknown, b: unknown, path: string, out: JsonDiffEntry[]): void {
  if (out.length >= MAX_ENTRIES) return;
  if (isPlainObj(a) && isPlainObj(b)) {
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const k of keys) {
      if (out.length >= MAX_ENTRIES) return;
      const p = `${path}.${k}`;
      if (!(k in a)) out.push({ path: p, op: "add", to: fmt(b[k]) });
      else if (!(k in b)) out.push({ path: p, op: "remove", from: fmt(a[k]) });
      else walk(a[k], b[k], p, out);
    }
    return;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    const max = Math.max(a.length, b.length);
    for (let i = 0; i < max; i++) {
      if (out.length >= MAX_ENTRIES) return;
      const p = `${path}[${i}]`;
      if (i >= a.length) out.push({ path: p, op: "add", to: fmt(b[i]) });
      else if (i >= b.length) out.push({ path: p, op: "remove", from: fmt(a[i]) });
      else walk(a[i], b[i], p, out);
    }
    return;
  }
  if (!equalScalars(a, b)) {
    out.push({ path, op: "change", from: fmt(a), to: fmt(b) });
  }
}