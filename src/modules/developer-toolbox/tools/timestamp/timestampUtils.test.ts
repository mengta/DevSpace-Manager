import { describe, expect, it } from "vitest";
import { describeTimestamp, formatInTimeZone, parseDateInput, parseTimestamp } from "./timestampUtils";

describe("parseTimestamp", () => {
  it("converts seconds with explicit unit 's'", () => {
    const r = parseTimestamp("1700000000", "s");
    expect(r.ok).toBe(true);
    expect(r.ms).toBe(1700000000000);
  });

  it("converts milliseconds with explicit unit 'ms'", () => {
    const r = parseTimestamp("1700000000123", "ms");
    expect(r.ok).toBe(true);
    expect(r.ms).toBe(1700000000123);
  });

  it("explicit unit does not confuse s and ms", () => {
    // Same digits interpreted under both units must differ by x1000
    const asSec = parseTimestamp("1700000000", "s");
    const asMs = parseTimestamp("1700000000", "ms");
    expect(asMs.ms).toBe((asSec.ms ?? 0) / 1000);
  });

  it("auto mode: 10 digits => seconds, 13 digits => milliseconds", () => {
    expect(parseTimestamp("1700000000", "auto").ms).toBe(1700000000000);
    expect(parseTimestamp("1700000000123", "auto").ms).toBe(1700000000123);
  });

  it("rejects non-numeric input", () => {
    expect(parseTimestamp("abc", "s").ok).toBe(false);
    expect(parseTimestamp("12x34", "s").ok).toBe(false);
    expect(parseTimestamp("", "s").ok).toBe(false);
  });

  it("rejects out-of-range values", () => {
    expect(parseTimestamp("99999999999999999999", "s").ok).toBe(false);
  });
});

describe("describeTimestamp", () => {
  it("derives UTC fields from epoch ms", () => {
    // 2023-11-14T22:13:20Z
    const r = describeTimestamp(1700000000000);
    expect(r.ok).toBe(true);
    expect(r.utc).toBe("2023-11-14 22:13:20");
    expect(r.iso).toBe("2023-11-14T22:13:20.000Z");
    expect(r.seconds).toBe(1700000000);
    expect(r.milliseconds).toBe(1700000000000);
  });
});

describe("parseDateInput", () => {
  it("parses ISO 8601", () => {
    const r = parseDateInput("2023-11-14T22:13:20Z");
    expect(r.ok).toBe(true);
    expect(r.ms).toBe(1700000000000);
  });

  it("parses 'YYYY-MM-DD HH:mm:ss' as local time", () => {
    const r = parseDateInput("2023-11-15 06:13:20");
    expect(r.ok).toBe(true);
    // Local time 06:13:20 == UTC 22:13:20 when UTC+8
    expect(r.ms).toBe(1700000000000);
  });

  it("rejects garbage dates", () => {
    expect(parseDateInput("not a date").ok).toBe(false);
    expect(parseDateInput("").ok).toBe(false);
  });
});

describe("formatInTimeZone", () => {
  it("formats in Asia/Shanghai (UTC+8)", () => {
    const r = formatInTimeZone(1700000000000, "Asia/Shanghai");
    expect(r.ok).toBe(true);
    expect(r.value).toBe("2023-11-15 06:13:20");
  });

  it("formats in UTC", () => {
    const r = formatInTimeZone(1700000000000, "UTC");
    expect(r.ok).toBe(true);
    expect(r.value).toBe("2023-11-14 22:13:20");
  });

  it("handles DST-aware zones", () => {
    // 2023-07-01 12:00 UTC = 08:00 in New York (EDT, UTC-4)
    const r = formatInTimeZone(Date.UTC(2023, 6, 1, 12, 0, 0), "America/New_York");
    expect(r.ok).toBe(true);
    expect(r.value).toBe("2023-07-01 08:00:00");
  });

  it("rejects invalid timezone names", () => {
    expect(formatInTimeZone(1700000000000, "Mars/Olympus").ok).toBe(false);
  });
});