import { describe, it, expect } from "vitest";
import {
  formatBytes,
  formatSpeed,
  formatPercent,
  formatTimestamp,
  formatDuration,
} from "@/utils/format";

describe("formatBytes", () => {
  it("returns 0 B for zero or negative", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(-1)).toBe("0 B");
  });

  it("formats bytes without decimals", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1023)).toBe("1023 B");
  });

  it("formats KB with one decimal", () => {
    expect(formatBytes(1024)).toBe("1.0 KB");
    expect(formatBytes(1536)).toBe("1.5 KB");
  });

  it("formats MB correctly", () => {
    expect(formatBytes(1048576)).toBe("1.0 MB");
    expect(formatBytes(5 * 1048576)).toBe("5.0 MB");
  });

  it("formats GB correctly", () => {
    expect(formatBytes(1073741824)).toBe("1.0 GB");
  });

  it("formats TB correctly", () => {
    expect(formatBytes(1099511627776)).toBe("1.0 TB");
  });

  it("respects decimals parameter", () => {
    expect(formatBytes(1536, 2)).toBe("1.50 KB");
    expect(formatBytes(1536, 0)).toBe("2 KB");
  });

  it("caps at PB", () => {
    expect(formatBytes(1125899906842624)).toBe("1.0 PB");
    expect(formatBytes(1125899906842624 * 1024)).toBe("1024.0 PB");
  });
});

describe("formatSpeed", () => {
  it("appends /s suffix", () => {
    expect(formatSpeed(1024)).toBe("1.0 KB/s");
    expect(formatSpeed(0)).toBe("0 B/s");
    expect(formatSpeed(1048576)).toBe("1.0 MB/s");
  });
});

describe("formatPercent", () => {
  it("returns 0% for zero total", () => {
    expect(formatPercent(50, 0)).toBe("0%");
    expect(formatPercent(50, -1)).toBe("0%");
  });

  it("calculates rounded percentage", () => {
    expect(formatPercent(50, 100)).toBe("50%");
    expect(formatPercent(33, 100)).toBe("33%");
    expect(formatPercent(66, 100)).toBe("66%");
    expect(formatPercent(1, 3)).toBe("33%");
  });

  it("caps at 100%", () => {
    expect(formatPercent(150, 100)).toBe("100%");
    expect(formatPercent(200, 100)).toBe("100%");
  });
});

describe("formatTimestamp", () => {
  it("returns dash for null or zero", () => {
    expect(formatTimestamp(null)).toBe("—");
    expect(formatTimestamp(0)).toBe("—");
    expect(formatTimestamp(-1)).toBe("—");
  });

  it("formats valid timestamp", () => {
    // 2025-01-01 00:00:00 UTC = 1735689600
    const ts = 1735689600;
    const result = formatTimestamp(ts);
    expect(result).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/);
  });
});

describe("formatDuration", () => {
  it("returns dash for null or zero start", () => {
    expect(formatDuration(null, 100)).toBe("—");
    expect(formatDuration(0, 100)).toBe("—");
    expect(formatDuration(-1, 100)).toBe("—");
  });

  it("formats seconds", () => {
    expect(formatDuration(100, 130)).toBe("30s");
    expect(formatDuration(100, 159)).toBe("59s");
  });

  it("formats minutes and seconds", () => {
    expect(formatDuration(100, 160)).toBe("1m 0s");
    expect(formatDuration(100, 220)).toBe("2m 0s");
    expect(formatDuration(100, 250)).toBe("2m 30s");
  });

  it("formats hours and minutes", () => {
    expect(formatDuration(100, 100 + 3600)).toBe("1h 0m");
    expect(formatDuration(100, 100 + 3600 + 120)).toBe("1h 2m");
  });

  it("uses current time when finishedAt is null", () => {
    const start = Math.floor(Date.now() / 1000) - 5;
    const result = formatDuration(start, null);
    // Should be around 5s, allow some variance
    expect(result).toMatch(/^\d+s$/);
  });
});