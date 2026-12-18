/** JSON formatting utilities. Pure functions — no side effects. */

export interface JsonErrorInfo {
  message: string;
  line: number;
  column: number;
}

export interface JsonResult {
  ok: boolean;
  output: string;
  error?: JsonErrorInfo;
}

function computeLineColumn(input: string, position: number): { line: number; column: number } {
  const clamped = Math.max(0, Math.min(position, input.length));
  const before = input.slice(0, clamped);
  const lines = before.split("\n");
  return { line: lines.length, column: lines[lines.length - 1].length + 1 };
}

function extractErrorInfo(input: string, err: unknown): JsonErrorInfo {
  const message = err instanceof Error ? err.message : String(err);
  // Format 1: "... at position 7 (line 1 column 8)"
  const lcMatch = message.match(/line (\d+) column (\d+)/i);
  if (lcMatch) {
    return { message, line: Number(lcMatch[1]), column: Number(lcMatch[2]) };
  }
  // Format 2: "Unexpected token } in JSON at position 25"
  const posMatch = message.match(/position (\d+)/i);
  if (posMatch) {
    const { line, column } = computeLineColumn(input, Number(posMatch[1]));
    return { message, line, column };
  }
  // Format 3 (new V8): "Unexpected token 'o', ..."1,\n  "b": oops\n}" is not valid JSON"
  // The context fragment is embedded verbatim (real newlines, raw quotes).
  const tokenMatch = message.match(/Unexpected token '(.+?)'/);
  const ctxMatch = message.match(/(?:\.\.\.)?"(.*)" is not valid JSON/s);
  if (tokenMatch && ctxMatch) {
    const anchor = input.indexOf(ctxMatch[1]);
    if (anchor >= 0) {
      const rel = input.indexOf(tokenMatch[1], anchor);
      if (rel >= 0) {
        const { line, column } = computeLineColumn(input, rel);
        return { message, line, column };
      }
    }
  }
  return { message, line: 1, column: 1 };
}

export function parseJson(input: string): { ok: true; value: unknown } | { ok: false; error: JsonErrorInfo } {
  try {
    return { ok: true, value: JSON.parse(input) };
  } catch (err) {
    return { ok: false, error: extractErrorInfo(input, err) };
  }
}

export function formatJson(input: string, indent: number = 2): JsonResult {
  const parsed = parseJson(input);
  if (!parsed.ok) {
    return { ok: false, output: "", error: parsed.error };
  }
  return { ok: true, output: JSON.stringify(parsed.value, null, indent) };
}

export function minifyJson(input: string): JsonResult {
  const parsed = parseJson(input);
  if (!parsed.ok) {
    return { ok: false, output: "", error: parsed.error };
  }
  return { ok: true, output: JSON.stringify(parsed.value) };
}

/** Build a single JSON document for the tree view (used with JsonTree.vue). */
export function toTreeValue(input: string): { ok: boolean; value?: unknown; error?: JsonErrorInfo } {
  const parsed = parseJson(input);
  if (!parsed.ok) return { ok: false, error: parsed.error };
  return { ok: true, value: parsed.value };
}

/** Escape a plain string as the content of a JSON string literal (no quotes). */
export function escapeJsonString(s: string): string {
  return JSON.stringify(s).slice(1, -1);
}

/** Unescape a JSON string body (without surrounding quotes). */
export function unescapeJsonString(s: string): { ok: boolean; value: string; error?: string } {
  try {
    const parsed = JSON.parse(`"${s}"`);
    if (typeof parsed !== "string") return { ok: false, value: "", error: "not a string" };
    return { ok: true, value: parsed };
  } catch {
    return { ok: false, value: "", error: "invalid escape sequence" };
  }
}