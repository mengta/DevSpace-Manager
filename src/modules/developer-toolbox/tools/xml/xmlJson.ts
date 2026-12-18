/**
 * XML <-> JSON conversion with the widely used xml2js-style conventions:
 *   attributes  -> "@name"
 *   text        -> "#text" (only when mixed with attributes/children)
 *   repeated tags -> arrays
 */

export interface XmlToJsonResult {
  ok: boolean;
  value?: unknown;
  error?: string;
}

export interface JsonToXmlResult {
  ok: boolean;
  xml?: string;
  error?: string;
}

function elementToJson(el: Element): unknown {
  const obj: Record<string, unknown> = {};
  for (const attr of Array.from(el.attributes)) {
    obj[`@${attr.name}`] = attr.value;
  }
  const children = Array.from(el.childNodes);
  const text = children
    .filter((n) => n.nodeType === n.TEXT_NODE)
    .map((n) => (n.textContent ?? "").trim())
    .filter(Boolean)
    .join(" ");
  const elementChildren = children.filter((n): n is Element => n.nodeType === n.ELEMENT_NODE);

  if (elementChildren.length === 0 && text === "" && Object.keys(obj).length === 0) {
    return "";
  }
  if (elementChildren.length === 0) {
    if (Object.keys(obj).length === 0) return text;
    if (text) obj["#text"] = text;
    return obj;
  }
  for (const child of elementChildren) {
    const value = elementToJson(child);
    const key = child.tagName;
    if (key in obj) {
      const cur = obj[key];
      if (Array.isArray(cur)) cur.push(value);
      else obj[key] = [cur, value];
    } else {
      obj[key] = value;
    }
  }
  if (text) obj["#text"] = text;
  return obj;
}

export function xmlToJson(doc: Document): XmlToJsonResult {
  const root = doc.documentElement;
  if (!root) return { ok: false, error: "no-root" };
  return { ok: true, value: { [root.tagName]: elementToJson(root) } };
}

const NAME_RE = /^[A-Za-z_:][\w:.-]*$/;

// Build in a real XML document so serialized output does not carry the HTML
// namespace that document.createElement would inject.
function xmlDocument(): Document {
  return document.implementation.createDocument(null, null, null);
}

function buildElement(name: string, value: unknown): Element {
  if (!NAME_RE.test(name)) throw new Error(`invalid-tag-name: ${name}`);
  const el = xmlDocument().createElement(name);
  if (value === null || value === undefined) return el;
  if (typeof value === "object" && !Array.isArray(value)) {
    const entries = Object.entries(value as Record<string, unknown>);
    let text = "";
    for (const [k, v] of entries) {
      if (k.startsWith("@")) {
        el.setAttribute(k.slice(1), String(v));
      } else if (k === "#text") {
        text = String(v);
      } else if (Array.isArray(v)) {
        for (const item of v) el.appendChild(buildElement(k, item));
      } else {
        el.appendChild(buildElement(k, v));
      }
    }
    if (text) el.textContent = text;
    return el;
  }
  if (Array.isArray(value)) {
    // Nested array without a named wrapper: repeat the same tag.
    for (const item of value) {
      const child = buildElement(name, item);
      // Avoid nesting: copy children over instead (rare case).
      while (child.firstChild) el.appendChild(child.firstChild);
      if (child.textContent && !child.firstChild) el.textContent = child.textContent;
    }
    return el;
  }
  el.textContent = String(value);
  return el;
}

export function jsonToXml(value: unknown, rootName = "root"): JsonToXmlResult {
  // rootName is kept for API compatibility; the root element name always
  // comes from the single top-level JSON key.
  void rootName;
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return { ok: false, error: "single-root-required" };
  }
  const top = value as Record<string, unknown>;
  const keys = Object.keys(top);
  if (keys.length !== 1) return { ok: false, error: "single-root-required" };
  try {
    const root = buildElement(keys[0], top[keys[0]]);
    const serialized = new XMLSerializer().serializeToString(root);
    return { ok: true, xml: serialized };
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : "invalid-json" };
  }
}