import { describe, expect, it } from "vitest";
import { diffLines } from "./diffUtils";

describe("diffLines", () => {
  it("marks all lines equal for identical inputs", () => {
    const r = diffLines("a\nb\nc", "a\nb\nc");
    expect(r.added).toBe(0);
    expect(r.removed).toBe(0);
    expect(r.lines.every((l) => l.op === "equal")).toBe(true);
  });

  it("detects pure additions", () => {
    const r = diffLines("a\nc", "a\nb\nc");
    expect(r.added).toBe(1);
    expect(r.removed).toBe(0);
    const addLine = r.lines.find((l) => l.op === "add");
    expect(addLine?.text).toBe("b");
    expect(addLine?.right).toBe(2);
  });

  it("detects pure removals", () => {
    const r = diffLines("a\nb\nc", "a\nc");
    expect(r.removed).toBe(1);
    const removeLine = r.lines.find((l) => l.op === "remove");
    expect(removeLine?.text).toBe("b");
    expect(removeLine?.left).toBe(2);
  });

  it("handles a mix of edits (version bump scenario)", () => {
    const left = "name: devspace\nversion: 0.1.0\ndebug: false";
    const right = "name: devspace\nversion: 0.2.0\ndebug: true";
    const r = diffLines(left, right);
    expect(r.added).toBe(2);
    expect(r.removed).toBe(2);
    expect(r.lines.filter((l) => l.op === "equal").length).toBe(1);
  });

  it("handles empty inputs", () => {
    expect(diffLines("", "a\nb").added).toBe(2);
    expect(diffLines("a\nb", "").removed).toBe(2);
    expect(diffLines("", "").lines.length).toBe(0);
  });

  it("assigns 1-based line numbers", () => {
    const r = diffLines("x\ny", "x\nz");
    const equal = r.lines.find((l) => l.op === "equal");
    expect(equal?.left).toBe(1);
    expect(equal?.right).toBe(1);
  });
});