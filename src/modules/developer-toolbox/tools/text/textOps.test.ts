import { describe, expect, it } from "vitest";
import {
  dedupeLines,
  removeEmptyLines,
  reverseLines,
  sortLines,
  textStats,
} from "./textOps";

describe("dedupeLines", () => {
  it("keeps first occurrences in order", () => {
    expect(dedupeLines("b\na\nb\na\nc")).toBe("b\na\nc");
  });

  it("empty string stays empty", () => {
    expect(dedupeLines("")).toBe("");
  });

  it("ignoreCase and trim options affect comparison only", () => {
    // ignoreCase lowercases the comparison key but keeps each line as-is.
    expect(dedupeLines("A\na\n a ", { ignoreCase: true })).toBe("A\n a ");
    expect(dedupeLines("x\n x \nx", { trimBeforeCompare: true })).toBe("x");
    // Combined: case-insensitive and whitespace-insensitive dedup.
    expect(dedupeLines("A\na\n a ", { ignoreCase: true, trimBeforeCompare: true })).toBe("A");
    // Without options, differently padded lines are distinct.
    expect(dedupeLines("x\n x \nx")).toBe("x\n x ");
  });
});

describe("sortLines", () => {
  it("sorts ascending/descending", () => {
    expect(sortLines("b\nc\na", "asc")).toBe("a\nb\nc");
    expect(sortLines("b\nc\na", "desc")).toBe("c\nb\na");
  });

  it("numeric mode compares leading numbers", () => {
    expect(sortLines("10\n2\n1", "asc", { numeric: true })).toBe("1\n2\n10");
    expect(sortLines("file10\nfile2", "asc", { numeric: true })).toBe("file2\nfile10");
    // Non-numeric lines sort after numeric ones.
    const r = sortLines("b\n3\n1", "asc", { numeric: true });
    expect(r.startsWith("1\n3")).toBe(true);
  });

  it("ignoreCase groups letters regardless of case", () => {
    expect(sortLines("banana\nApple\ncherry", "asc", { ignoreCase: true })).toBe("Apple\nbanana\ncherry");
  });

  it("empty string stays empty", () => {
    expect(sortLines("", "asc")).toBe("");
  });
});

describe("reverseLines / removeEmptyLines", () => {
  it("reverses line order", () => {
    expect(reverseLines("1\n2\n3")).toBe("3\n2\n1");
    expect(reverseLines("")).toBe("");
  });

  it("removes blank lines including whitespace-only", () => {
    expect(removeEmptyLines("a\n\nb\n   \nc")).toBe("a\nb\nc");
  });
});

describe("textStats", () => {
  it("counts chars, words, lines and UTF-8 bytes", () => {
    const s = textStats("hello 世界\nsecond line");
    expect(s.chars).toBe("hello 世界\nsecond line".length);
    expect(s.words).toBe(4);
    expect(s.lines).toBe(2);
    expect(s.nonEmptyLines).toBe(2);
    // "hello " = 6 bytes, "世界" = 6 bytes, "\n" = 1, "second line" = 11
    expect(s.bytes).toBe(24);
    expect(s.charsNoWhitespace).toBe("hello世界secondline".length);
  });

  it("empty text has zero lines", () => {
    const s = textStats("");
    expect(s.lines).toBe(0);
    expect(s.words).toBe(0);
    expect(s.bytes).toBe(0);
  });
});