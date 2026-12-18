/** Convert a parsed JSON value into a table model for the Table View. */

export interface JsonTableModel {
  kind: "rows" | "kv" | "scalar" | "empty";
  columns: string[];
  rows: string[][];
}

function isPlainObj(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

function cell(v: unknown): string {
  if (v === null) return "null";
  if (v === undefined) return "";
  if (typeof v === "string") return v;
  try {
    return JSON.stringify(v);
  } catch {
    return String(v);
  }
}

export function toTableModel(value: unknown): JsonTableModel {
  if (value === null || value === undefined) {
    return { kind: "empty", columns: [], rows: [] };
  }
  if (Array.isArray(value)) {
    if (value.length === 0) return { kind: "empty", columns: [], rows: [] };
    const allObjs = value.every(isPlainObj);
    if (allObjs) {
      // Column set = union of keys in first-seen order.
      const columns: string[] = [];
      for (const o of value as Record<string, unknown>[]) {
        for (const k of Object.keys(o)) {
          if (!columns.includes(k)) columns.push(k);
        }
      }
      const rows = (value as Record<string, unknown>[]).map((o) => columns.map((c) => cell(o[c])));
      return { kind: "rows", columns, rows };
    }
    return { kind: "rows", columns: ["value"], rows: value.map((v) => [cell(v)]) };
  }
  if (isPlainObj(value)) {
    const entries = Object.entries(value);
    return { kind: "kv", columns: ["key", "value"], rows: entries.map(([k, v]) => [k, cell(v)]) };
  }
  return { kind: "scalar", columns: ["value"], rows: [[cell(value)]] };
}