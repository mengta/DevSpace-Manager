/** Timestamp / date conversion utilities. All computation is local. */

export type TimeUnit = "s" | "ms" | "auto";

export interface TimestampResult {
  ok: boolean;
  /** milliseconds since epoch (normalized internally) */
  ms?: number;
  error?: string;
}

/** Parse a numeric timestamp with an explicit unit; "auto" guesses by digit count. */
export function parseTimestamp(input: string, unit: TimeUnit): TimestampResult {
  const trimmed = input.trim();
  if (!trimmed) return { ok: false, error: "empty" };
  if (!/^-?\d+(\.\d+)?$/.test(trimmed)) {
    return { ok: false, error: "not-a-number" };
  }
  const num = Number(trimmed);
  if (!Number.isFinite(num)) return { ok: false, error: "not-a-number" };

  let ms: number;
  if (unit === "s") {
    ms = num * 1000;
  } else if (unit === "ms") {
    ms = num;
  } else {
    // auto: 10 digits => seconds, 13 digits => milliseconds; 11-12 digits are
    // ambiguous and treated as milliseconds/10^2? Keep simple: >99999999999 => ms.
    ms = Math.abs(num) >= 1e11 ? num : num * 1000;
  }
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return { ok: false, error: "out-of-range" };
  return { ok: true, ms };
}

export interface DatePartsResult {
  ok: boolean;
  /** local time "YYYY-MM-DD HH:mm:ss" */
  local?: string;
  /** UTC "YYYY-MM-DD HH:mm:ss" */
  utc?: string;
  /** ISO 8601 with timezone, e.g. 2026-12-15T10:30:00.000Z */
  iso?: string;
  seconds?: number;
  milliseconds?: number;
  /** weekday name via Intl, e.g. "Mon" */
  weekdayUtc?: string;
  error?: string;
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

export function describeTimestamp(ms: number): DatePartsResult {
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return { ok: false, error: "out-of-range" };
  return {
    ok: true,
    local: `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`,
    utc: `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())} ${pad(date.getUTCHours())}:${pad(date.getUTCMinutes())}:${pad(date.getUTCSeconds())}`,
    iso: date.toISOString(),
    seconds: Math.floor(ms / 1000),
    milliseconds: ms,
    weekdayUtc: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][date.getUTCDay()],
  };
}

/** Parse a human date (ISO 8601 or "YYYY-MM-DD HH:mm:ss") into epoch ms. */
export function parseDateInput(input: string): TimestampResult {
  const trimmed = input.trim();
  if (!trimmed) return { ok: false, error: "empty" };
  // Accept "YYYY-MM-DD HH:mm:ss" by converting to ISO form.
  const m = trimmed.match(/^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})(?::(\d{2})(?:\.(\d+))?)?$/);
  let candidate = trimmed;
  if (m) {
    candidate = `${m[1]}-${m[2]}-${m[3]}T${m[4]}:${m[5]}:${m[6] ?? "00"}${m[7] ? "." + m[7] : ""}`;
  }
  const date = new Date(candidate);
  if (Number.isNaN(date.getTime())) {
    return { ok: false, error: "invalid-date" };
  }
  return { ok: true, ms: date.getTime() };
}

/** Convert epoch ms into a target IANA timezone (e.g. "Asia/Shanghai"). */
export function formatInTimeZone(ms: number, timeZone: string, locale: string = "en-US"): { ok: boolean; value?: string; error?: string } {
  try {
    const dtf = new Intl.DateTimeFormat(locale, {
      timeZone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    });
    const parts = dtf.formatToParts(new Date(ms));
    const get = (type: string) => parts.find((p) => p.type === type)?.value ?? "";
    const value = `${get("year")}-${get("month")}-${get("day")} ${get("hour")}:${get("minute")}:${get("second")}`;
    return { ok: true, value };
  } catch {
    return { ok: false, error: "invalid-timezone" };
  }
}

export function nowMs(): number {
  return Date.now();
}
// ---- Common formats ---------------------------------------------------------

export type CommonFormatKey = "iso" | "utc" | "local" | "date" | "epoch_s" | "epoch_ms" | "relative";

export interface CommonFormat {
  key: CommonFormatKey;
  value: string;
}

export function relativeFromNow(ms: number, now: number = Date.now(), locale: string = "en-US"): string {
  const diff = ms - now;
  const abs = Math.abs(diff);
  if (Math.round(diff / 1000) === 0) {
    // Intl.RelativeTimeFormat has no "now" wording of its own.
    return locale.startsWith("zh") ? "现在" : "now";
  }
  const units: [number, Intl.RelativeTimeFormatUnit][] = [
    [365 * 86400000, "year"],
    [30 * 86400000, "month"],
    [86400000, "day"],
    [3600000, "hour"],
    [60000, "minute"],
    [1000, "second"],
  ];
  const rtf = new Intl.RelativeTimeFormat(locale, { numeric: "always" });
  for (const [unitMs, unit] of units) {
    if (abs >= unitMs) return rtf.format(Math.round(diff / unitMs), unit);
  }
  return rtf.format(Math.round(diff / 1000), "second");
}

/** One-click-copyable representations of an instant. */
export function commonFormats(ms: number): CommonFormat[] {
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return [];
  const described = describeTimestamp(ms);
  return [
    { key: "iso", value: date.toISOString() },
    { key: "utc", value: date.toUTCString() },
    { key: "local", value: described.local ?? "" },
    { key: "date", value: date.toISOString().slice(0, 10) },
    { key: "epoch_s", value: String(Math.floor(ms / 1000)) },
    { key: "epoch_ms", value: String(ms) },
    { key: "relative", value: relativeFromNow(ms) },
  ];
}