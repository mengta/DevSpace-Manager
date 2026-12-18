import { describe, expect, it } from "vitest";
import { commonFormats, parseTimestamp, relativeFromNow } from "./timestampUtils";

// Fixed reference point: 2026-12-17T12:00:00Z.
const NOW = Date.UTC(2026, 11, 17, 12, 0, 0);
const MS = NOW;
const SECONDS = Math.floor(MS / 1000);

describe("parseTimestamp auto detection", () => {
  it("treats small numbers as seconds and large as milliseconds", () => {
    expect(parseTimestamp(String(SECONDS), "auto").ms).toBe(MS);
    expect(parseTimestamp(String(MS), "auto").ms).toBe(MS);
    expect(parseTimestamp(String(SECONDS), "s").ms).toBe(MS);
    expect(parseTimestamp(String(MS), "ms").ms).toBe(MS);
  });

  it("boundary: 1e11 threshold", () => {
    expect(parseTimestamp("99999999999", "auto").ms).toBe(99999999999 * 1000);
    expect(parseTimestamp("100000000000", "auto").ms).toBe(100000000000);
  });

  it("rejects non-numeric input", () => {
    expect(parseTimestamp("abc", "auto").ok).toBe(false);
    expect(parseTimestamp("", "auto").ok).toBe(false);
  });
});

describe("commonFormats", () => {
  it("covers iso/utc/local/date/epoch keys", () => {
    const formats = commonFormats(MS);
    const byKey = Object.fromEntries(formats.map((f) => [f.key, f.value]));
    expect(byKey.iso).toBe("2026-12-17T12:00:00.000Z");
    expect(byKey.utc).toContain("GMT");
    expect(byKey.date).toBe("2026-12-17");
    expect(byKey.epoch_s).toBe(String(SECONDS));
    expect(byKey.epoch_ms).toBe(String(MS));
    expect(byKey.relative).toBeDefined();
  });
});

describe("relativeFromNow", () => {
  it("reports future and past distances", () => {
    const future = relativeFromNow(MS + 3 * 86400000, NOW);
    expect(future).toContain("3");
    expect(future).toContain("day");
    const past = relativeFromNow(MS - 7200000, NOW);
    expect(past).toContain("2");
    expect(past).toContain("hour");
    expect(past).toContain("ago");
  });

  it("now-ish times render as 'now'", () => {
    expect(relativeFromNow(MS, NOW)).toBe("now");
  });

  it("switches unit at month/day boundaries", () => {
    const day = relativeFromNow(MS + 2 * 86400000, NOW);
    expect(day).toContain("day");
    const month = relativeFromNow(MS + 45 * 86400000, NOW);
    expect(month).toContain("month");
  });
});