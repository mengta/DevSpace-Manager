import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import { useScanStore } from "@/stores/scan";

describe("scan store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
  });

  it("run fills environments and clears the scanning flag", async () => {
    invokeMock.mockResolvedValue([
      {
        tool: "Docker",
        display_name: "Docker",
        installed: true,
        directories: [{ id: "d1", migratable: true }],
      },
    ]);
    const s = useScanStore();
    expect(s.scanning).toBe(false);
    await s.run();
    expect(invokeMock.mock.calls[0][0]).toBe("scan_default");
    expect(s.environments).toHaveLength(1);
    expect(s.scanning).toBe(false);
    expect(s.lastError).toBeNull();
  });

  it("run records the error and resets scanning", async () => {
    invokeMock.mockRejectedValue(new Error("scan boom"));
    const s = useScanStore();
    await s.run();
    expect(s.lastError).toBe("scan boom");
    expect(s.scanning).toBe(false);
  });

  it("loadCached only fills state when the cache is present", async () => {
    invokeMock.mockResolvedValueOnce(null);
    const s = useScanStore();
    await s.loadCached();
    expect(s.environments).toHaveLength(0);
    invokeMock.mockResolvedValueOnce([
      { tool: "Maven", installed: true, directories: [] },
    ]);
    await s.loadCached();
    expect(s.environments).toHaveLength(1);
  });
});