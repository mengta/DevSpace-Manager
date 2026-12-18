import { describe, expect, it } from "vitest";
import { formatXml, minifyXml, parseXml, toXmlTree } from "./xmlUtils";

const PRETTY = `<project version="1.0">
  <name>DevSpace</name>
  <tools>
    <tool name="json"/>
  </tools>
</project>`;

const COMPACT = `<project version="1.0"><name>DevSpace</name><tools><tool name="json"/></tools></project>`;

describe("parseXml", () => {
  it("parses well-formed XML", () => {
    expect(parseXml(COMPACT).ok).toBe(true);
  });

  it("rejects unclosed tags with an error", () => {
    const r = parseXml("<a><b></a>");
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error.message.length).toBeGreaterThan(0);
    }
  });

  it("rejects mismatched quotes", () => {
    expect(parseXml('<a attr="x></a>').ok).toBe(false);
  });
});

describe("formatXml", () => {
  it("formats compact XML with indentation", () => {
    const r = formatXml(COMPACT, 2);
    expect(r.ok).toBe(true);
    expect(r.output).toBe(PRETTY);
  });

  it("keeps a single text child inline", () => {
    const r = formatXml("<root><a>text</a></root>", 2);
    expect(r.ok).toBe(true);
    expect(r.output).toBe("<root>\n  <a>text</a>\n</root>");
  });

  it("preserves the XML declaration", () => {
    const r = formatXml('<?xml version="1.0"?><a/>', 2);
    expect(r.ok).toBe(true);
    expect(r.output.startsWith('<?xml version="1.0"?>')).toBe(true);
  });

  it("propagates parse errors", () => {
    expect(formatXml("<a><b></a>", 2).ok).toBe(false);
  });
});

describe("minifyXml", () => {
  it("removes whitespace between elements", () => {
    const r = minifyXml(PRETTY);
    expect(r.ok).toBe(true);
    expect(r.output).toBe(COMPACT);
  });

  it("keeps meaningful text content", () => {
    const r = minifyXml("<a>hello <b/>world</a>");
    expect(r.ok).toBe(true);
    expect(r.output).toContain("hello");
    expect(r.output).toContain("world");
  });
});

describe("toXmlTree", () => {
  it("builds a tree with attributes and text", () => {
    const parsed = parseXml('<root id="1"><child>txt</child></root>');
    expect(parsed.ok).toBe(true);
    if (parsed.ok) {
      const tree = toXmlTree(parsed.doc);
      expect(tree.name).toBe("root");
      expect(tree.attrs["id"]).toBe("1");
      expect(tree.children[0].name).toBe("child");
      expect(tree.children[0].text).toBe("txt");
    }
  });
});