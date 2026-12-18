import { describe, expect, it } from "vitest";
import { DirType, ScanStatus } from "@/types";
import type { ManagedDirectory } from "@/types";
import { canDelete, canMigrate, dirActionState, type DirBusyState } from "./componentState";

function dir(overrides: Partial<ManagedDirectory> = {}): ManagedDirectory {
  return {
    id: "d1",
    tool: "Cargo" as ManagedDirectory["tool"],
    dir_type: DirType.Cache,
    path: "C:\\t\\registry",
    size_bytes: 1000,
    installed: true,
    migratable: true,
    not_migratable_reason: null,
    migrated_to: null,
    config_key: null,
    drive_letter: "C",
    scan_status: ScanStatus.Completed,
    resolve_source: "Inferred" as ManagedDirectory["resolve_source"],
    ...overrides,
  };
}

function busy(overrides: Partial<DirBusyState> = {}): DirBusyState {
  return {
    deleting: new Set<string>(),
    migrating: new Set<string>(),
    rescanning: new Set<string>(),
    errors: new Map<string, string>(),
    ...overrides,
  };
}

describe("dirActionState", () => {
  it("cache with size → available", () => {
    expect(dirActionState(dir(), busy())).toBe("available");
  });

  it("deletion in flight → deleting (per path, not global)", () => {
    const b = busy({ deleting: new Set(["C:\\t\\registry"]) });
    expect(dirActionState(dir(), b)).toBe("deleting");
    expect(dirActionState(dir({ path: "C:\\t\\other" }), b)).toBe("available");
  });

  it("migration in flight → migrating", () => {
    const b = busy({ migrating: new Set(["C:\\t\\registry"]) });
    expect(dirActionState(dir(), b)).toBe("migrating");
  });

  it("tool rescan in flight → rescanning for all its dirs", () => {
    const b = busy({ rescanning: new Set(["Cargo"]) });
    expect(dirActionState(dir(), b)).toBe("rescanning");
    expect(dirActionState(dir({ tool: "Maven" as ManagedDirectory["tool"] }), b)).toBe("available");
  });

  it("completed scan with size 0 → empty", () => {
    expect(dirActionState(dir({ size_bytes: 0 }), busy())).toBe("empty");
  });

  it("partial scan with size 0 is NOT empty (lower bound only)", () => {
    expect(dirActionState(dir({ size_bytes: 0, scan_status: ScanStatus.Partial }), busy())).toBe("available");
    expect(dirActionState(dir({ size_bytes: 0, scan_status: ScanStatus.Timeout }), busy())).toBe("available");
  });

  it("already migrated → empty (no second delete/migrate)", () => {
    expect(dirActionState(dir({ migrated_to: "D:\\moved" }), busy())).toBe("empty");
  });

  it("failed operation → error for that path only", () => {
    const b = busy({ errors: new Map([["C:\\t\\registry", "boom"]]) });
    expect(dirActionState(dir(), b)).toBe("error");
    expect(dirActionState(dir({ path: "C:\\t\\other" }), b)).toBe("available");
  });

  it("data dirs still report available but canDelete refuses them", () => {
    const d = dir({ dir_type: DirType.Data });
    expect(dirActionState(d, busy())).toBe("available");
    expect(canDelete(d, busy())).toBe(false);
  });
});

describe("canDelete / canMigrate", () => {
  it("available cache allows delete and migrate", () => {
    expect(canDelete(dir(), busy())).toBe(true);
    expect(canMigrate(dir(), busy())).toBe(true);
  });

  it("empty dir allows neither (AC1/AC2)", () => {
    const d = dir({ size_bytes: 0 });
    expect(canDelete(d, busy())).toBe(false);
    expect(canMigrate(d, busy())).toBe(false);
  });

  it("deleting dir allows neither (AC8: no concurrent delete+migrate)", () => {
    const b = busy({ deleting: new Set(["C:\\t\\registry"]) });
    expect(canDelete(dir(), b)).toBe(false);
    expect(canMigrate(dir(), b)).toBe(false);
  });

  it("dependency requires the confirm path but stays deletable", () => {
    expect(canDelete(dir({ dir_type: DirType.Dependency }), busy())).toBe(true);
  });

  it("non-migratable dir cannot migrate", () => {
    expect(canMigrate(dir({ migratable: false }), busy())).toBe(false);
  });
});