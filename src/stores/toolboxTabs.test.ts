import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useToolboxTabsStore } from "./toolboxTabs";

beforeEach(() => {
  localStorage.clear();
  setActivePinia(createPinia());
});

describe("toolboxTabs store", () => {
  it("opens a tool as a new tab and activates it", () => {
    const store = useToolboxTabsStore();
    const id = store.openTool("json-formatter");
    expect(store.tabs).toHaveLength(1);
    expect(store.activeTabId).toBe(id);
    const tab = store.tabs[0];
    expect(tab.toolId).toBe("json-formatter");
  });

  it("re-opening the same tool activates the existing tab (no duplicates)", () => {
    const store = useToolboxTabsStore();
    const first = store.openTool("json-formatter");
    store.openTool("base64");
    const again = store.openTool("json-formatter");
    expect(again).toBe(first);
    expect(store.tabs).toHaveLength(2);
    expect(store.activeTabId).toBe(first);
  });

  it("sessions are scoped per tab id", () => {
    const store = useToolboxTabsStore();
    const a = store.openTool("json-formatter");
    const b = store.openTool("base64");
    const sa = store.ensureSession(a, { input: "" });
    sa.input = "hello";
    const sb = store.ensureSession(b, { input: "" });
    expect(sb.input).toBe("");
    const sa2 = store.ensureSession(a, { input: "", output: "" });
    expect(sa2.input).toBe("hello");
    expect(sa2.output).toBe("");
  });

  it("closing a tab removes its session and selects a neighbour", () => {
    const store = useToolboxTabsStore();
    const a = store.openTool("json-formatter");
    const b = store.openTool("base64");
    store.ensureSession(a, { input: "x" });
    store.activate(b);
    store.closeTab(b);
    expect(store.tabs.map((t) => t.id)).toEqual([a]);
    expect(store.activeTabId).toBe(a);
    expect(store.ensureSession(a, { input: "" }).input).toBe("x");
  });

  it("closing the active tab activates the next one (or the last)", () => {
    const store = useToolboxTabsStore();
    const a = store.openTool("json-formatter");
    const b = store.openTool("base64");
    const c = store.openTool("jwt-parser");
    store.activate(a);
    store.closeTab(a);
    expect(store.activeTabId).toBe(b);
    store.closeTab(c);
    expect(store.tabs.map((t) => t.id)).toEqual([b]);
    expect(store.activeTabId).toBe(b);
  });

  it("closed tabs can be reopened; reopening replaces same-tool entry", () => {
    const store = useToolboxTabsStore();
    const a = store.openTool("json-formatter");
    const b = store.openTool("base64");
    store.closeTab(b);
    expect(store.closedTabs[0].id).toBe(b);
    const reopened = store.reopenClosedTab();
    expect(reopened).toBe(b);
    expect(store.tabs.map((t) => t.id)).toEqual([a, b]);
    expect(store.activeTabId).toBe(b);
  });

  it("reopenClosedTab returns null when nothing was closed", () => {
    const store = useToolboxTabsStore();
    expect(store.reopenClosedTab()).toBeNull();
  });

  it("activateNth switches by 1-based position", () => {
    const store = useToolboxTabsStore();
    const a = store.openTool("json-formatter");
    const b = store.openTool("base64");
    store.activateNth(1);
    expect(store.activeTabId).toBe(a);
    store.activateNth(2);
    expect(store.activeTabId).toBe(b);
    expect(store.activateNth(5)).toBe(false);
  });

  it("primary actions are registered per tab and cleared on overwrite", () => {
    const store = useToolboxTabsStore();
    const id = store.openTool("json-formatter");
    let ran = 0;
    store.setMainAction(id, () => {
      ran += 1;
    });
    store.triggerMainAction(id);
    expect(ran).toBe(1);
    store.triggerMainAction(null);
    store.triggerMainAction("missing");
    const second = () => {
      ran += 10;
    };
    store.setMainAction(id, second);
    store.clearMainAction(id, () => {
      ran += 100;
    });
    store.triggerMainAction(id);
    expect(ran).toBe(11);
  });

  it("persists tabs to localStorage without session content", () => {
    const store = useToolboxTabsStore();
    const id = store.openTool("json-formatter");
    store.ensureSession(id, { input: "secret-token-content" });
    store.openTool("base64");
    const raw = localStorage.getItem("dsm-toolbox-tabs")!;
    expect(JSON.parse(raw).map((t: { toolId: string }) => t.toolId)).toEqual(["json-formatter", "base64"]);
    expect(raw).not.toContain("secret-token-content");
  });
});