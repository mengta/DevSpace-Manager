import { describe, expect, it } from "vitest";
import { countMatches, replaceAll } from "./textUtils";

const TEXT = "DevSpace Manager devspace MANAGER devspace";

describe("countMatches", () => {
  it("counts case-insensitively by default", () => {
    expect(countMatches(TEXT, "devspace", { caseSensitive: false, useRegex: false }).matches).toBe(3);
  });

  it("respects case sensitivity", () => {
    expect(countMatches(TEXT, "devspace", { caseSensitive: true, useRegex: false }).matches).toBe(2);
    // TEXT contains "Manager" and "MANAGER" — lowercase "manager" matches none
    expect(countMatches(TEXT, "manager", { caseSensitive: true, useRegex: false }).matches).toBe(0);
    expect(countMatches(TEXT, "manager", { caseSensitive: false, useRegex: false }).matches).toBe(2);
  });

  it("counts regex matches", () => {
    expect(countMatches("a1b22c333", "\\d+", { caseSensitive: false, useRegex: true }).matches).toBe(3);
  });

  it("supports regex anchors and flags interplay", () => {
    expect(countMatches("Foo foo FOO", "foo", { caseSensitive: false, useRegex: true }).matches).toBe(3);
    expect(countMatches("Foo foo FOO", "foo", { caseSensitive: true, useRegex: true }).matches).toBe(1);
  });

  it("returns an error for invalid regex", () => {
    const r = countMatches("abc", "([", { caseSensitive: false, useRegex: true });
    expect(r.ok).toBe(false);
    expect(r.error).toBe("invalid-regex");
  });

  it("returns zero for empty find", () => {
    expect(countMatches("abc", "", { caseSensitive: false, useRegex: false }).matches).toBe(0);
  });

  it("treats plain mode find as literal, not a pattern", () => {
    expect(countMatches("a.c abc", "a.c", { caseSensitive: false, useRegex: false }).matches).toBe(1);
  });
});

describe("replaceAll", () => {
  it("replaces all occurrences (case-insensitive)", () => {
    const r = replaceAll(TEXT, "devspace", "DS", { caseSensitive: false, useRegex: false });
    expect(r.matches).toBe(3);
    expect(r.output).toBe("DS Manager devspace MANAGER devspace".replace("devspace", "DS").replace("devspace", "DS"));
  });

  it("plain mode inserts replacement literally ($ not special)", () => {
    const r = replaceAll("ab", "b", "$&$", { caseSensitive: false, useRegex: false });
    expect(r.output).toBe("a$&$");
  });

  it("regex mode supports capture groups", () => {
    const r = replaceAll("2026-12-15", "(\\d{4})-(\\d{2})-(\\d{2})", "$3/$2/$1", {
      caseSensitive: false,
      useRegex: true,
    });
    expect(r.output).toBe("15/12/2026");
    expect(r.matches).toBe(1);
  });

  it("regex mode replaces every match globally", () => {
    const r = replaceAll("a1b22c333", "\\d+", "#", { caseSensitive: false, useRegex: true });
    expect(r.output).toBe("a#b#c#");
  });

  it("respects case sensitivity in replace", () => {
    const r = replaceAll("Foo foo", "foo", "bar", { caseSensitive: true, useRegex: false });
    expect(r.output).toBe("Foo bar");
    expect(r.matches).toBe(1);
  });

  it("returns error for invalid regex without touching the text", () => {
    const r = replaceAll("abc", "([", "x", { caseSensitive: false, useRegex: true });
    expect(r.ok).toBe(false);
    expect(r.output).toBe("abc");
  });

  it("keeps text unchanged for empty find", () => {
    expect(replaceAll("abc", "", "x", { caseSensitive: false, useRegex: false }).output).toBe("abc");
  });
});