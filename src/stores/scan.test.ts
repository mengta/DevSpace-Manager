import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { ScanStatus, ToolType } from "@/types";
import type { DevEnvironment, DirClearResult, ManagedDirectory } from "@/types";

// Mock the invoke layer BEFORE importing the store (vitest hoists this).
const scanMocks = vi.hoisted(() => ({
  default: vi.fn(),
  getCached: vi.fn(),
  refresh: vi.fn(),
  rescanTool: vi.fn(),
  clear: vi.fn(),
}));

vi.mock("@/composables/useScan", () => ({
  useScan: () => scanMocks,
}));

import { useScanStore } from "@/stores/scan";

function dir(path: string, size: number, overrides: Partial<ManagedDirectory> = {}): ManagedDirectory {
  return {
    id: `t-${path}`,
    tool: "Cargo" as ManagedDirectory["tool"],
    dir_type: "Cache" as ManagedDirectory["dir_type"],
    path,
    size_bytes: size,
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

function env(tool: string, dirs: ManagedDirectory[]): DevEnvironment {
  return {
    tool: tool as DevEnvironment["tool"],
    display_name: tool,
    installed: true,
    version: null,
    executable_path: null,
    directories: dirs,
    health: "Unknown" as DevEnvironment["health"],
    supports_official_config: false,
  };
}

function clearResult(status: DirClearResult["status"], overrides: Partial<DirClearResult> = {}): DirClearResult {
  return {
    path: "C:\\t\\registry",
    tool: "Cargo" as DirClearResult["tool"],
    dir_type: "Cache" as DirClearResult["dir_type"],
    removed_files: 5,
    removed_bytes: 900,
    failed_files: 0,
    status,
    remaining_files: 0,
    remaining_bytes: 0,
    ...overrides,
  };
}

function sizeOf(store: ReturnType<typeof useScanStore>, path = "C:\\t\\registry"): number {
  const all = store.environments.flatMap((e) => e.directories);
  return all.find((d) => d.path === path)?.size_bytes ?? -1;
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.clearAllMocks();
  const store = useScanStore();
  store.environments = [env("Cargo", [dir("C:\\t\\registry", 1000)])];
});

describe("scan store: delete → verify → rescan pipeline", () => {
  it("successful delete triggers a per-tool rescan and reflects the new size (AC3/AC6)", async () => {
    const store = useScanStore();
    scanMocks.clear.mockResolvedValue(clearResult("completed"));
    // Post-delete rescan finds the emptied directory on disk.
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 0)]));

    const result = await store.clear("C:\\t\\registry");

    expect(result.status).toBe("completed");
    expect(scanMocks.rescanTool).toHaveBeenCalledTimes(1);
    expect(scanMocks.rescanTool).toHaveBeenCalledWith("Cargo");
    expect(sizeOf(store)).toBe(0);
    expect(store.deletingDirs.has("C:\\t\\registry")).toBe(false);
    expect(store.dirErrors.size).toBe(0);
  });

  it("partial delete shows the VERIFIED remaining size, never the old one (AC4)", async () => {
    const store = useScanStore();
    scanMocks.clear.mockResolvedValue(
      clearResult("partial", { failed_files: 2, remaining_files: 3, remaining_bytes: 300 })
    );
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 250)]));

    await store.clear("C:\\t\\registry");
    expect(sizeOf(store)).toBe(250);
  });

  it("the verified residue is applied BEFORE the rescan lands (no stale window)", async () => {
    const store = useScanStore();
    let resolveRescan: (v: DevEnvironment) => void = () => {};
    scanMocks.clear.mockResolvedValue(clearResult("completed", { removed_bytes: 900 }));
    scanMocks.rescanTool.mockImplementation(
      () => new Promise<DevEnvironment>((resolve) => (resolveRescan = resolve))
    );

    const pending = store.clear("C:\\t\\registry");
    // Yield until the clear result is applied but the rescan is still pending.
    await vi.waitFor(() => expect(sizeOf(store)).toBe(0));
    resolveRescan(env("Cargo", [dir("C:\\t\\registry", 0)]));
    await pending;
    expect(sizeOf(store)).toBe(0);
  });

  it("empty result zeroes the row immediately (AC1/AC3)", async () => {
    const store = useScanStore();
    scanMocks.clear.mockResolvedValue(clearResult("empty"));
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 0)]));

    await store.clear("C:\\t\\registry");
    expect(sizeOf(store)).toBe(0);
  });

  it("failed delete keeps the old size and records a per-path error (AC5)", async () => {
    const store = useScanStore();
    scanMocks.clear.mockRejectedValue({ code: "SAFETY_REJECTED", message: "boom" });

    await expect(store.clear("C:\\t\\registry")).rejects.toMatchObject({ message: "boom" });
    expect(sizeOf(store)).toBe(1000);
    expect(store.dirErrors.get("C:\\t\\registry")).toBe("boom");
    expect(scanMocks.rescanTool).not.toHaveBeenCalled();
    expect(store.deletingDirs.has("C:\\t\\registry")).toBe(false);
  });

  it("duplicate delete while in flight is rejected (AC8, no double delete)", async () => {
    const store = useScanStore();
    let resolveClear: (v: DirClearResult) => void = () => {};
    scanMocks.clear.mockImplementation(
      () => new Promise<DirClearResult>((resolve) => (resolveClear = resolve))
    );
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 0)]));

    const first = store.clear("C:\\t\\registry");
    await expect(store.clear("C:\\t\\registry")).rejects.toThrow(/duplicate delete/i);
    resolveClear(clearResult("completed"));
    await first;
    expect(scanMocks.clear).toHaveBeenCalledTimes(1);
  });

  it("rescanTool replaces only that tool's rows — other tools untouched (AC10)", async () => {
    const store = useScanStore();
    store.environments = [
      env("Cargo", [dir("C:\\t\\registry", 1000)]),
      env("Maven", [dir("C:\\t\\m2", 2000)]),
    ];
    scanMocks.clear.mockResolvedValue(clearResult("completed"));
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 0)]));

    await store.clear("C:\\t\\registry");
    expect(sizeOf(store)).toBe(0);
    expect(sizeOf(store, "C:\\t\\m2")).toBe(2000);
  });

  it("rescanTool resolves the pending per-path error (AC7: manual rescan heals)", async () => {
    const store = useScanStore();
    store.dirErrors.set("C:\\t\\registry", "stale");
    scanMocks.rescanTool.mockResolvedValue(env("Cargo", [dir("C:\\t\\registry", 0)]));

    await store.rescanTool(ToolType.Cargo);
    expect(store.dirErrors.size).toBe(0);
    expect(sizeOf(store)).toBe(0);
  });

  it("concurrent rescans of the same tool coalesce into one invoke (AC8)", async () => {
    const store = useScanStore();
    let resolveRescan: (v: DevEnvironment) => void = () => {};
    scanMocks.rescanTool.mockImplementation(
      () => new Promise<DevEnvironment>((resolve) => (resolveRescan = resolve))
    );

    const a = store.rescanTool(ToolType.Cargo);
    const b = store.rescanTool(ToolType.Cargo);
    resolveRescan(env("Cargo", [dir("C:\\t\\registry", 0)]));
    await Promise.all([a, b]);
    expect(scanMocks.rescanTool).toHaveBeenCalledTimes(1);
  });
});