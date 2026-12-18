/** Line-oriented text operations for the Text tool. All pure, local. */

export type SortOrder = "asc" | "desc";

export interface LineOpOptions {
  ignoreCase?: boolean;
  trimBeforeCompare?: boolean;
  numeric?: boolean;
}

function prepare(line: string, opts: LineOpOptions): string {
  let s = line;
  if (opts.trimBeforeCompare) s = s.trim();
  if (opts.ignoreCase) s = s.toLowerCase();
  return s;
}

/** Remove duplicate lines, keeping first occurrences in order. */
export function dedupeLines(text: string, opts: LineOpOptions = {}): string {
  const lines = text.split("\n");
  const seen = new Set<string>();
  const out: string[] = [];
  for (const line of lines) {
    const key = prepare(line, opts);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(line);
  }
  return out.join("\n");
}

function leadingNumber(line: string): number | null {
  const m = /^\s*[-+]?\d+(?:\.\d+)?/.exec(line);
  if (!m) return null;
  const n = Number(m[0].trim());
  return Number.isFinite(n) ? n : null;
}

export function sortLines(text: string, order: SortOrder, opts: LineOpOptions = {}): string {
  const lines = [...text.split("\n")];
  const collator = new Intl.Collator(opts.ignoreCase ? ["en", "und"] : undefined, {
    sensitivity: opts.ignoreCase ? "accent" : "variant",
    numeric: opts.numeric,
  });
  lines.sort((x, y) => {
    if (opts.numeric) {
      const nx = leadingNumber(x);
      const ny = leadingNumber(y);
      if (nx !== null && ny !== null && nx !== ny) return nx - ny;
      if (nx !== null && ny === null) return -1;
      if (nx === null && ny !== null) return 1;
    }
    const cmp = collator.compare(prepare(x, opts), prepare(y, opts));
    return cmp;
  });
  if (order === "desc") lines.reverse();
  return lines.join("\n");
}

export function reverseLines(text: string): string {
  return text.split("\n").reverse().join("\n");
}

export function removeEmptyLines(text: string): string {
  return text
    .split("\n")
    .filter((line) => line.trim() !== "")
    .join("\n");
}

export interface TextStats {
  chars: number;
  charsNoWhitespace: number;
  words: number;
  lines: number;
  nonEmptyLines: number;
  /** UTF-8 byte length. */
  bytes: number;
}

export function textStats(text: string): TextStats {
  const lines = text.split("\n");
  return {
    chars: text.length,
    charsNoWhitespace: text.replace(/\s/g, "").length,
    words: (text.match(/\S+/g) ?? []).length,
    lines: text === "" ? 0 : lines.length,
    nonEmptyLines: lines.filter((l) => l.trim() !== "").length,
    bytes: new TextEncoder().encode(text).length,
  };
}