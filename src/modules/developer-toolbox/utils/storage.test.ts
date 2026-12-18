import { beforeEach, describe, expect, it } from "vitest";
import {
  loadClosedToolTabs,
  loadFavorites,
  loadHistory,
  loadRecent,
  loadToolTabs,
  recordHistoryEntry,
  recordRecent,
  saveClosedToolTabs,
  saveFavorites,
  saveHistory,
  saveRecent,
  saveToolTabs,
  type HistoryEntry,
} from "./storage";

beforeEach(() => {
  localStorage.clear();
});

// ---- favorites / recent (existing behavior, must not regress) --------------

describe("favorites", () => {
  it("round-trips and defaults to empty", () => {
    expect(loadFavorites()).toEqual([]);
    saveFavorites(["json-formatter", "base64"]);
    expect(loadFavorites()).toEqual(["json-formatter", "base64"]);
  });

  it("filters malformed entries", () => {
    localStorage.setItem("dsm-toolbox-favorites", JSON.stringify(["a", 1, null, "b"]));
    expect(loadFavorites()).toEqual(["a", "b"]);
  });

  it("corrupt JSON is treated as empty", () => {
    localStorage.setItem("dsm-toolbox-favorites", "{oops");
    expect(loadFavorites()).toEqual([]);
  });
});

describe("recent", () => {
  it("round-trips and caps the list", () => {
    expect(loadRecent()).toEqual([]);
    saveRecent(Array.from({ length: 10 }, (_, i) => ({ id: `t${i}`, ts: i })));
    expect(loadRecent()).toHaveLength(6);
  });

  it("recordRecent dedups and puts the tool first", () => {
    let entries = [
      { id: "a", ts: 1 },
      { id: "b", ts: 2 },
    ];
    entries = recordRecent(entries, "a");
    expect(entries.map((e) => e.id)).toEqual(["a", "b"]);
    entries = recordRecent(entries, "c");
    expect(entries.map((e) => e.id)).toEqual(["c", "a", "b"]);
  });

  it("filters malformed entries", () => {
    localStorage.setItem("dsm-toolbox-recent", JSON.stringify([{ id: "a", ts: 1 }, { id: 2 }, "x"]));
    expect(loadRecent()).toEqual([{ id: "a", ts: 1 }]);
  });
});

// ---- workspace tabs (new) ---------------------------------------------------

describe("tabs persistence", () => {
  it("round-trips tool tabs (ids only)", () => {
    saveToolTabs([
      { id: "tab-1", toolId: "json-formatter" },
      { id: "tab-2", toolId: "base64" },
    ]);
    expect(loadToolTabs()).toEqual([
      { id: "tab-1", toolId: "json-formatter" },
      { id: "tab-2", toolId: "base64" },
    ]);
  });

  it("filters malformed entries", () => {
    localStorage.setItem("dsm-toolbox-tabs", JSON.stringify([{ id: 1 }, null, { id: "a", toolId: "x" }]));
    expect(loadToolTabs()).toEqual([{ id: "a", toolId: "x" }]);
  });

  it("handles corrupt JSON as empty", () => {
    localStorage.setItem("dsm-toolbox-tabs", "{not json");
    expect(loadToolTabs()).toEqual([]);
    expect(loadClosedToolTabs()).toEqual([]);
  });

  it("closed tabs round-trip", () => {
    saveClosedToolTabs([{ id: "tab-9", toolId: "jwt-parser" }]);
    expect(loadClosedToolTabs()).toEqual([{ id: "tab-9", toolId: "jwt-parser" }]);
  });
});

// ---- processing history (new) -----------------------------------------------

describe("processing history", () => {
  it("records metadata entries (never content)", () => {
    const entries = recordHistoryEntry([], "json-formatter", "format", 1234);
    expect(entries).toHaveLength(1);
    expect(entries[0]).toMatchObject({ toolId: "json-formatter", action: "format", size: 1234 });
    expect(Object.keys(entries[0])).toEqual(["toolId", "action", "ts", "size"]);
  });

  it("dedups identical actions within one second", () => {
    let entries = recordHistoryEntry([], "base64", "encode", 10);
    entries = recordHistoryEntry(entries, "base64", "encode", 10);
    expect(entries).toHaveLength(1);
  });

  it("caps at 50 entries, newest first", () => {
    let entries: HistoryEntry[] = [];
    for (let i = 0; i < 60; i++) {
      entries = recordHistoryEntry(entries, `tool-${i}`, "run", i);
    }
    expect(entries).toHaveLength(50);
    expect(entries[0].toolId).toBe("tool-59");
  });

  it("save/load round-trip and corrupt-tolerance", () => {
    saveHistory(recordHistoryEntry([], "jwt-parser", "parse", 100));
    expect(loadHistory()).toHaveLength(1);
    expect(loadHistory()[0].toolId).toBe("jwt-parser");
    localStorage.setItem("dsm-toolbox-history", "corrupt");
    expect(loadHistory()).toEqual([]);
  });
});