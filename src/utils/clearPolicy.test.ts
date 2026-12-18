import { describe, it, expect } from "vitest";
import {
  clearButtonVisibility,
  isIncompleteScan,
  sizeDisplay,
  isBatchSelectable,
  defaultSelectedIds,
} from "@/utils/clearPolicy";
import { DirType, ScanStatus } from "@/types";
import type { ManagedDirectory } from "@/types";

describe("clearButtonVisibility (R1-08)", () => {
  it("shows the button directly for Cache dirs", () => {
    expect(clearButtonVisibility(DirType.Cache)).toBe("shown");
  });

  it("requires a second confirmation for Dependency dirs", () => {
    expect(clearButtonVisibility(DirType.Dependency)).toBe("confirm");
  });

  it("hides the button for Data dirs (WSL/Docker)", () => {
    expect(clearButtonVisibility(DirType.Data)).toBe("hidden");
  });

  it("covers every DirType value exhaustively", () => {
    const values = Object.values(DirType);
    expect(values).toHaveLength(3);
    for (const v of values) {
      expect(["shown", "confirm", "hidden"]).toContain(clearButtonVisibility(v));
    }
  });
});

describe("isIncompleteScan (R1-11)", () => {
  it("flags Partial and Timeout as incomplete", () => {
    expect(isIncompleteScan(ScanStatus.Partial)).toBe(true);
    expect(isIncompleteScan(ScanStatus.Timeout)).toBe(true);
  });

  it("treats Completed as complete", () => {
    expect(isIncompleteScan(ScanStatus.Completed)).toBe(false);
  });
});

describe("sizeDisplay (R1-11 / AC1-5)", () => {
  const fmt = (n: number) => `${n} B`;

  it("prefixes an approximation mark for incomplete scans", () => {
    expect(sizeDisplay(ScanStatus.Timeout, 123, fmt)).toBe("≈ 123 B");
    expect(sizeDisplay(ScanStatus.Partial, 123, fmt)).toBe("≈ 123 B");
  });

  it("shows the exact value for completed scans", () => {
    expect(sizeDisplay(ScanStatus.Completed, 123, fmt)).toBe("123 B");
  });
});
function dir(
  id: string,
  dir_type: DirType,
  scan_status?: ScanStatus
): ManagedDirectory {
  return {
    id,
    tool: "Maven" as ManagedDirectory["tool"],
    dir_type,
    path: `C:\\t\\${id}`,
    size_bytes: 100,
    installed: true,
    migratable: true,
    not_migratable_reason: null,
    migrated_to: null,
    config_key: null,
    drive_letter: "C",
    scan_status: scan_status ?? ScanStatus.Completed,
    resolve_source: "Inferred" as ManagedDirectory["resolve_source"],
  };
}

describe("isBatchSelectable (D4 final)", () => {
  it("selects Cache+Completed dirs", () => {
    expect(isBatchSelectable(dir("a", DirType.Cache, ScanStatus.Completed))).toBe(true);
    expect(isBatchSelectable(dir("a", DirType.Cache))).toBe(true); // missing status defaults to Completed
  });

  it("never selects Data dirs", () => {
    expect(isBatchSelectable(dir("w", DirType.Data, ScanStatus.Completed))).toBe(false);
  });

  it("never selects statistically-incomplete dirs", () => {
    expect(isBatchSelectable(dir("p", DirType.Cache, ScanStatus.Partial))).toBe(false);
    expect(isBatchSelectable(dir("t", DirType.Cache, ScanStatus.Timeout))).toBe(false);
  });
});

describe("defaultSelectedIds (D4 final)", () => {
  it("pre-checks every Cache+Completed directory only", () => {
    const dirs = [
      dir("cache1", DirType.Cache),
      dir("cache2", DirType.Cache),
      dir("dep1", DirType.Dependency), // never pre-checked
      dir("data1", DirType.Data), // never selectable
      dir("partial", DirType.Cache, ScanStatus.Partial), // forced out
    ];
    const selected = defaultSelectedIds(dirs);
    expect([...selected]).toEqual(["cache1", "cache2"]);
  });

  it("returns an empty set when nothing is eligible", () => {
    const selected = defaultSelectedIds([dir("d", DirType.Data), dir("p", DirType.Cache, ScanStatus.Timeout)]);
    expect(selected.size).toBe(0);
  });
});