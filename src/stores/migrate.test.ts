import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import type { MigrateRequest } from "@/types";

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import { useMigrateStore } from "@/stores/migrate";

const req = {} as unknown as MigrateRequest;

describe("migrate store state machine", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invokeMock.mockReset();
  });

  it("a successful start flips running on and stays on", async () => {
    invokeMock.mockResolvedValue("task-1");
    const s = useMigrateStore();
    const id = await s.start(req);
    expect(id).toBe("task-1");
    expect(s.running).toBe(true);
    expect(s.currentTaskId).toBe("task-1");
    expect(s.lastResult).toBeNull();
  });

  it("a failed start clears running and surfaces the error", async () => {
    invokeMock.mockRejectedValue(new Error("conflict"));
    const s = useMigrateStore();
    await expect(s.start(req)).rejects.toThrow("conflict");
    expect(s.running).toBe(false);
  });

  it("setFinished records the terminal result", () => {
    const s = useMigrateStore();
    s.running = true;
    s.setFinished("completed");
    expect(s.running).toBe(false);
    expect(s.lastResult).toBe("completed");
    s.setFinished("rolled_back");
    expect(s.lastResult).toBe("rolled_back");
  });

  it("reset clears running, result and task id", async () => {
    invokeMock.mockResolvedValue("task-2");
    const s = useMigrateStore();
    await s.start(req);
    s.reset();
    expect(s.running).toBe(false);
    expect(s.lastResult).toBeNull();
    expect(s.currentTaskId).toBeNull();
    expect(s.precheck).toBeNull();
  });
});