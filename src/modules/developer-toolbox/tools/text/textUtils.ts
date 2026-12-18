/** Text find & replace utilities (plain text or regex, no file IO). */

export interface FindOptions {
  caseSensitive: boolean;
  useRegex: boolean;
}

export interface FindResult {
  ok: boolean;
  matches: number;
  error?: string;
}

export interface ReplaceResult extends FindResult {
  output: string;
}

function buildRegExp(find: string, options: FindOptions, global: boolean): RegExp | null {
  const flags = `${options.caseSensitive ? "" : "i"}${global ? "g" : ""}`;
  try {
    return new RegExp(find, flags);
  } catch {
    return null;
  }
}

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** Count matches of `find` in `text`. Returns error for invalid regex. */
export function countMatches(text: string, find: string, options: FindOptions): FindResult {
  if (find === "") return { ok: true, matches: 0 };
  if (options.useRegex) {
    const re = buildRegExp(find, options, true);
    if (!re) return { ok: false, matches: 0, error: "invalid-regex" };
    const matches = text.match(re);
    return { ok: true, matches: matches ? matches.length : 0 };
  }
  const re = buildRegExp(escapeRegExp(find), options, true);
  if (!re) return { ok: false, matches: 0, error: "invalid-regex" };
  const matches = text.match(re);
  return { ok: true, matches: matches ? matches.length : 0 };
}

/** Replace all matches. Replacement follows JS String.replace semantics for
 *  regex mode ($1, $& ...); plain mode is literal. */
export function replaceAll(text: string, find: string, replacement: string, options: FindOptions): ReplaceResult {
  if (find === "") return { ok: true, matches: 0, output: text };
  if (options.useRegex) {
    const re = buildRegExp(find, options, true);
    if (!re) return { ok: false, matches: 0, output: text, error: "invalid-regex" };
    const countResult = countMatches(text, find, options);
    return { ok: true, matches: countResult.matches, output: text.replace(re, replacement) };
  }
  // Plain mode: literal replacement (escape $ to avoid replace semantics).
  const literal = replacement.replace(/\$/g, "$$$$");
  const re = buildRegExp(escapeRegExp(find), options, true);
  if (!re) return { ok: false, matches: 0, output: text, error: "invalid-regex" };
  const countResult = countMatches(text, find, options);
  return { ok: true, matches: countResult.matches, output: text.replace(re, literal) };
}