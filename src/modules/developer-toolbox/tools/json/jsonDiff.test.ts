import { describe, expect, it } from "vitest";
import { diffJsonValues } from "./jsonDiff";

describe("diffJsonValues", () => {
  it("identical values produce no entries", () => {
    const v = { a: 1, b: [1, 2], c: { d: "x" } };
    expect(diffJsonValues(v, JSON.parse(JSON.stringify(v)))).toEqual([]);
  });

  it("detects added, removed and changed keys with paths", () => {
    const diff = diffJsonValues({ a: 1, b: 2 }, { a: 1, b: 3, c: 4 });
    expect(diff).toContainEqual({ path: "$.b", op: "change", from: "2", to: "3" });
    expect(diff).toContainEqual({ path: "$.c", op: "add", to: "4" });
  });

  it("removed keys report the old value", () => {
    const diff = diffJsonValues({ a: 1, gone: { x: 2 } }, { a: 1 });
    expect(diff).toContainEqual({ path: "$.gone", op: "remove", from: '{"x":2}' });
  });

  it("array index diff reports positional add/remove", () => {
    const diff = diffJsonValues({ list: [1, 2, 3] }, { list: [1, 9] });
    expect(diff).toContainEqual({ path: "$.list[1]", op: "change", from: "2", to: "9" });
    expect(diff).toContainEqual({ path: "$.list[2]", op: "remove", from: "3" });
  });

  it("type changes are reported as change", () => {
    const diff = diffJsonValues({ a: [1] }, { a: { 0: 1 } });
    expect(diff).toEqual([{ path: "$.a", op: "change", from: "[1]", to: '{"0":1}' }]);
  });

  it("string vs number with same text differs", () => {
    expect(diffJsonValues({ a: "1" }, { a: 1 })).toEqual([
      { path: "$.a", op: "change", from: '"1"', to: "1" },
    ]);
  });

  it("caps output at 500 entries", () => {
    const big = Object.fromEntries(Array.from({ length: 1000 }, (_, i) => [`k${i}`, i]));
    const big2 = Object.fromEntries(Array.from({ length: 1000 }, (_, i) => [`k${i}`, i + 1]));
    expect(diffJsonValues(big, big2)).toHaveLength(500);
  });
});