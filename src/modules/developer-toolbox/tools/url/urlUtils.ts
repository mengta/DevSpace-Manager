/** URL encode/decode utilities (full URL vs. component mode). */

export type UrlMode = "component" | "full";
export type UrlDirection = "encode" | "decode";

export interface UrlResult {
  ok: boolean;
  output: string;
  error?: string;
  /** Warning text shown alongside a successful result (e.g. stray % signs). */
  warning?: string;
}

export function urlTransform(input: string, mode: UrlMode, direction: UrlDirection): UrlResult {
  if (!input) return { ok: true, output: "" };
  try {
    if (direction === "encode") {
      const output = mode === "component" ? encodeURIComponent(input) : encodeURI(input);
      return { ok: true, output };
    }
    const output = mode === "component" ? decodeURIComponent(input) : decodeURI(input);
    // After decoding, flag malformed escapes that survived (e.g. "100%").
    let warning: string | undefined;
    if (/%(?![0-9a-fA-F]{2})/.test(input)) {
      warning = "stray-percent";
    }
    return { ok: true, output, warning };
  } catch {
    return { ok: false, output: "", error: "invalid-url-escape" };
  }
}