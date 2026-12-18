import { describe, expect, it } from "vitest";
import { parseXml } from "./xmlUtils";
import { jsonToXml, xmlToJson } from "./xmlJson";

const XML = `<?xml version="1.0"?>
<catalog id="1">
  <book lang="en"><title>A</title><price>10</price></book>
  <book lang="zh"><title>B</title><price>20</price></book>
  <meta/>
</catalog>`;

describe("xmlToJson", () => {
  it("converts attributes, text and repeated tags per convention", () => {
    const r = xmlToJson(parseXml(XML).ok ? (parseXml(XML) as { ok: true; doc: Document }).doc : new Document());
    expect(r.ok).toBe(true);
    const value = r.value as Record<string, Record<string, unknown>>;
    const catalog = value.catalog;
    expect(catalog["@id"]).toBe("1");
    const books = catalog.book as Record<string, unknown>[];
    expect(books).toHaveLength(2);
    expect(books[0]["@lang"]).toBe("en");
    expect(books[0].title).toBe("A");
    expect(catalog.meta).toBe("");
  });

  it("mixed content keeps #text alongside children", () => {
    const doc = parseXml("<r>hello<a>1</a></r>");
    expect(doc.ok).toBe(true);
    if (doc.ok) {
      const r = xmlToJson(doc.doc);
      expect((r.value as Record<string, unknown>).r).toEqual({ a: "1", "#text": "hello" });
    }
  });
});

describe("jsonToXml", () => {
  it("rebuilds XML from the converted JSON (round-trip)", () => {
    const parsed = parseXml(XML);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    const j = xmlToJson(parsed.doc);
    expect(j.ok).toBe(true);
    const back = jsonToXml(j.value);
    expect(back.ok).toBe(true);
    const re = parseXml(back.xml!);
    expect(re.ok).toBe(true);
    if (re.ok) {
      const j2 = xmlToJson(re.doc);
      expect(j2.value).toEqual(j.value);
    }
  });

  it("rejects non-single-root JSON", () => {
    expect(jsonToXml({ a: 1, b: 2 }).ok).toBe(false);
    expect(jsonToXml([1, 2]).ok).toBe(false);
    expect(jsonToXml("str").ok).toBe(false);
    expect(jsonToXml({}).ok).toBe(false);
  });

  it("rejects invalid tag names", () => {
    expect(jsonToXml({ root: { "bad name": 1 } }).ok).toBe(false);
    expect(jsonToXml({ root: { "1bad": 1 } }).ok).toBe(false);
  });

  it("repeated keys via arrays produce repeated elements", () => {
    const r = jsonToXml({ root: { item: [{ id: "1" }, { id: "2" }] } });
    expect(r.ok).toBe(true);
    expect((r.xml ?? "").match(/<item>/g)?.length).toBe(2);
  });
});