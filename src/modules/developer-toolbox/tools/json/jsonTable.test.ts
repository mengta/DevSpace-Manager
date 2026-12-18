import { describe, expect, it } from "vitest";
import { toTableModel } from "./jsonTable";

describe("toTableModel", () => {
  it("arrays of plain objects -> union columns, first-seen order", () => {
    const m = toTableModel([
      { a: 1, b: 2 },
      { b: 3, c: 4 },
    ]);
    expect(m.kind).toBe("rows");
    expect(m.columns).toEqual(["a", "b", "c"]);
    expect(m.rows).toEqual([
      ["1", "2", ""],
      ["", "3", "4"],
    ]);
  });

  it("arrays of scalars -> single value column", () => {
    const m = toTableModel([1, "x", null]);
    expect(m.kind).toBe("rows");
    expect(m.columns).toEqual(["value"]);
    expect(m.rows).toEqual([["1"], ["x"], ["null"]]);
  });

  it("objects -> key/value rows", () => {
    const m = toTableModel({ k1: "v1", nested: { x: 1 } });
    expect(m.kind).toBe("kv");
    expect(m.rows).toEqual([
      ["k1", "v1"],
      ["nested", '{"x":1}'],
    ]);
  });

  it("nested values are stringified as JSON", () => {
    const m = toTableModel([{ id: 1, tags: ["a", "b"] }]);
    expect(m.rows[0][1]).toBe('["a","b"]');
  });

  it("scalars and nulls/empty arrays -> scalar/empty kinds", () => {
    expect(toTableModel(42).kind).toBe("scalar");
    expect(toTableModel("s").kind).toBe("scalar");
    expect(toTableModel(null).kind).toBe("empty");
    expect(toTableModel([]).kind).toBe("empty");
  });
});