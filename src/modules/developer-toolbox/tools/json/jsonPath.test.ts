import { describe, expect, it } from "vitest";
import { formatPathValue, queryJsonPath } from "./jsonPath";

const STORE = {
  store: {
    book: [
      { title: "A", price: 10 },
      { title: "B", price: 20 },
    ],
    bicycle: { color: "red", price: 15 },
  },
};

describe("queryJsonPath", () => {
  it("rejects empty and non-$ paths", () => {
    expect(queryJsonPath(STORE, "").ok).toBe(false);
    expect(queryJsonPath(STORE, "store.book").ok).toBe(false);
    expect(queryJsonPath(STORE, ".store").ok).toBe(false);
  });

  it("rejects unsupported syntax (slices, filters)", () => {
    expect(queryJsonPath(STORE, "$.book[0:2]").ok).toBe(false);
    expect(queryJsonPath(STORE, "$.book[?(@.price>10)]").ok).toBe(false);
    expect(queryJsonPath(STORE, "$book").ok).toBe(false);
  });

  it("resolves child members and quoted names", () => {
    expect(queryJsonPath(STORE, "$.store.bicycle.color").values).toEqual(["red"]);
    expect(queryJsonPath(STORE, "$['store']['bicycle']['color']").values).toEqual(["red"]);
  });

  it("resolves array indexes including negatives", () => {
    expect(queryJsonPath(STORE, "$.store.book[0].title").values).toEqual(["A"]);
    expect(queryJsonPath(STORE, "$.store.book[-1].title").values).toEqual(["B"]);
    expect(queryJsonPath(STORE, "$.store.book[5].title").values).toEqual([]);
  });

  it("supports wildcards over objects and arrays", () => {
    expect(queryJsonPath(STORE, "$.store.book[*].title").values).toEqual(["A", "B"]);
    const vals = queryJsonPath(STORE, "$.store.bicycle.*")!.values as unknown[];
    expect(vals).toContain("red");
    expect(vals).toContain(15);
  });

  it("supports recursive descent", () => {
    expect(queryJsonPath(STORE, "$..price").values).toEqual([10, 20, 15]);
    expect(queryJsonPath(STORE, "$..title").values).toEqual(["A", "B"]);
  });

  it("supports unions of indexes and names", () => {
    expect(queryJsonPath(STORE, "$.store.book[0,1].title").values).toEqual(["A", "B"]);
    expect(queryJsonPath(STORE, "$.store['book','bicycle']").values?.length).toBe(2);
  });

  it("missing members produce empty results, not errors", () => {
    const r = queryJsonPath(STORE, "$.store.nope");
    expect(r.ok).toBe(true);
    expect(r.values).toEqual([]);
  });

  it("formatPathValue keeps strings plain and structures as JSON", () => {
    expect(formatPathValue("x")).toBe("x");
    expect(formatPathValue(null)).toBe("null");
    expect(formatPathValue({ a: 1 })).toBe('{"a":1}');
    expect(formatPathValue([1, 2])).toBe("[1,2]");
  });
});