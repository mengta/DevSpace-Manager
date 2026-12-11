import { describe, it, expect, beforeEach, vi } from "vitest";
import { useToast } from "@/composables/useToast";

describe("useToast", () => {
  beforeEach(() => {
    const { clear } = useToast();
    clear();
  });

  it("starts with empty toasts", () => {
    const { toasts } = useToast();
    expect(toasts.value).toHaveLength(0);
  });

  it("info adds a toast", () => {
    const { info, toasts } = useToast();
    info("hello");
    expect(toasts.value).toHaveLength(1);
    expect(toasts.value[0].type).toBe("info");
    expect(toasts.value[0].message).toBe("hello");
  });

  it("success adds a toast", () => {
    const { success, toasts } = useToast();
    success("done");
    expect(toasts.value).toHaveLength(1);
    expect(toasts.value[0].type).toBe("success");
  });

  it("warning adds a toast", () => {
    const { warning, toasts } = useToast();
    warning("careful");
    expect(toasts.value[0].type).toBe("warning");
  });

  it("error adds a toast", () => {
    const { error, toasts } = useToast();
    error("failed");
    expect(toasts.value[0].type).toBe("error");
  });

  it("remove deletes by id", () => {
    const { info, remove, toasts } = useToast();
    const id = info("test");
    expect(toasts.value).toHaveLength(1);
    remove(id);
    expect(toasts.value).toHaveLength(0);
  });

  it("clear removes all", () => {
    const { info, success, error, clear, toasts } = useToast();
    info("a");
    success("b");
    error("c");
    expect(toasts.value).toHaveLength(3);
    clear();
    expect(toasts.value).toHaveLength(0);
  });

  it("auto-removes after duration", () => {
    vi.useFakeTimers();
    const { info, toasts } = useToast();
    info("temp", 1000);
    expect(toasts.value).toHaveLength(1);
    vi.advanceTimersByTime(1000);
    expect(toasts.value).toHaveLength(0);
    vi.useRealTimers();
  });

  it("duration 0 means no auto-remove", () => {
    vi.useFakeTimers();
    const { info, toasts } = useToast();
    info("persistent", 0);
    vi.advanceTimersByTime(10000);
    expect(toasts.value).toHaveLength(1);
    vi.useRealTimers();
  });

  it("ids are unique and incrementing", () => {
    const { info, toasts } = useToast();
    info("a");
    info("b");
    info("c");
    expect(toasts.value[0].id).toBeLessThan(toasts.value[1].id);
    expect(toasts.value[1].id).toBeLessThan(toasts.value[2].id);
  });
});