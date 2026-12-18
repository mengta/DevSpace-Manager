/** XML formatting/validation utilities using the browser DOMParser. Local only. */

export interface XmlErrorInfo {
  message: string;
  line: number;
  column: number;
}

export interface XmlResult {
  ok: boolean;
  output: string;
  error?: XmlErrorInfo;
}

/** Parse an XML string; returns the document or an error with line/column when available. */
export function parseXml(input: string): { ok: true; doc: Document } | { ok: false; error: XmlErrorInfo } {
  const doc = new DOMParser().parseFromString(input, "application/xml");
  const parserError = doc.querySelector("parsererror");
  if (parserError) {
    const text = parserError.textContent || "Invalid XML";
    let line = 1;
    let column = 1;
    // Chromium: "... (line 3, column 5)" style info embedded in the message.
    const lc = text.match(/line\s+(\d+)[,\s]+column\s+(\d+)/i) || text.match(/(\d+):(\d+)/);
    if (lc) {
      line = Number(lc[1]);
      column = Number(lc[2]);
    }
    return {
      ok: false,
      error: { message: text.trim().split("\n")[0].slice(0, 300), line, column },
    };
  }
  return { ok: true, doc };
}

function serializeAttrs(el: Element): string {
  let out = "";
  for (const attr of Array.from(el.attributes)) {
    const escaped = attr.value
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/"/g, "&quot;");
    out += ` ${attr.name}="${escaped}"`;
  }
  return out;
}

function serializeNode(node: Node, indentStr: string, depth: number): string[] {
  const pad = indentStr.repeat(depth);
  if (node.nodeType === Node.TEXT_NODE) {
    const text = (node.textContent || "").trim();
    return text ? [pad + text] : [];
  }
  if (node.nodeType === Node.COMMENT_NODE) {
    return [`${pad}<!--${node.textContent || ""}-->`];
  }
  if (node.nodeType === Node.CDATA_SECTION_NODE) {
    return [`${pad}<![CDATA[${node.textContent || ""}]]>`];
  }
  if (node.nodeType !== Node.ELEMENT_NODE) return [];

  const el = node as Element;
  // Meaningful children = everything that is not whitespace-only text.
  const meaningful = Array.from(el.childNodes).filter(
    (child) => !(child.nodeType === Node.TEXT_NODE && !/[^\s]/.test(child.textContent || ""))
  );

  if (meaningful.length === 0) {
    return [`${pad}<${el.tagName}${serializeAttrs(el)}/>`];
  }
  // Single short text child stays inline: <a>text</a>
  if (meaningful.length === 1 && meaningful[0].nodeType === Node.TEXT_NODE) {
    const inner = (meaningful[0].textContent || "").trim();
    return [`${pad}<${el.tagName}${serializeAttrs(el)}>${inner}</${el.tagName}>`];
  }
  const open = `${pad}<${el.tagName}${serializeAttrs(el)}>`;
  const children = meaningful.flatMap((child) => serializeNode(child, indentStr, depth + 1));
  return [open, ...children, `${pad}</${el.tagName}>`];
}

export function formatXml(input: string, indentSize: number = 2): XmlResult {
  const parsed = parseXml(input);
  if (!parsed.ok) return { ok: false, output: "", error: parsed.error };
  const lines = serializeNode(parsed.doc.documentElement, " ".repeat(indentSize), 0);
  const declaration = input.trimStart().startsWith("<?")
    ? input.trimStart().slice(0, input.trimStart().indexOf("?>") + 2) + "\n"
    : "";
  return { ok: true, output: declaration + lines.join("\n") };
}

/** Remove whitespace-only text nodes between elements, then serialize. */
export function minifyXml(input: string): XmlResult {
  const parsed = parseXml(input);
  if (!parsed.ok) return { ok: false, output: "", error: parsed.error };
  const doc = parsed.doc;
  const walker = doc.createTreeWalker(doc, NodeFilter.SHOW_TEXT);
  const toRemove: Node[] = [];
  let current = walker.nextNode();
  while (current) {
    if (!/[^\s]/.test(current.textContent || "")) {
      toRemove.push(current);
    }
    current = walker.nextNode();
  }
  for (const n of toRemove) n.parentNode?.removeChild(n);
  return { ok: true, output: new XMLSerializer().serializeToString(doc) };
}

// ---- Tree view model -----------------------------------------------------

export interface XmlNode {
  name: string;
  attrs: Record<string, string>;
  children: XmlNode[];
  text: string;
}

export function toXmlTree(doc: Document): XmlNode {
  function convert(el: Element): XmlNode {
    const attrs: Record<string, string> = {};
    for (const attr of Array.from(el.attributes)) attrs[attr.name] = attr.value;
    const children: XmlNode[] = [];
    const textParts: string[] = [];
    for (const child of Array.from(el.childNodes)) {
      if (child.nodeType === Node.TEXT_NODE) {
        const t = (child.textContent || "").trim();
        if (t) textParts.push(t);
      } else if (child.nodeType === Node.ELEMENT_NODE) {
        children.push(convert(child as Element));
      }
    }
    return { name: el.tagName, attrs, children, text: textParts.join(" ") };
  }
  return convert(doc.documentElement);
}

// ---- Escape helpers (XML mode, shared with the escape tool) ----------------

export function escapeXmlText(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

export function unescapeXmlText(s: string): { ok: boolean; value: string; error?: string } {
  // Only the five predefined XML entities are allowed — no arbitrary entities.
  const map: Record<string, string> = {
    "&amp;": "&",
    "&lt;": "<",
    "&gt;": ">",
    "&quot;": '"',
    "&apos;": "'",
  };
  // Longest-first replacement, then reject any leftover entity references.
  let out = s.replace(/&(amp|lt|gt|quot|apos);/g, (m) => map[m]);
  if (/&[^&\s]*;/.test(out)) {
    return { ok: false, value: out, error: "unknown XML entity" };
  }
  return { ok: true, value: out };
}
// ---- XPath ------------------------------------------------------------------

export interface XPathQueryResult {
  ok: boolean;
  results?: string[];
  count?: number;
  error?: string;
}

function stringifyNodeValue(node: Node): string {
  if (node.nodeType === Node.ELEMENT_NODE) return (node as Element).outerHTML;
  return node.textContent ?? String(node.nodeValue ?? "");
}

/**
 * Evaluate an XPath 1.0 expression against the XML document.
 * Namespace prefixes declared on the root element are resolved automatically;
 * for documents using a default namespace, use local-name() in the expression.
 */
export function queryXPath(input: string, expression: string): XPathQueryResult {
  if (!expression.trim()) return { ok: false, error: "empty-xpath" };
  const parsed = parseXml(input);
  if (!parsed.ok) return { ok: false, error: "invalid-xml" };
  try {
    const nsMap = new Map<string, string>();
    const root = parsed.doc.documentElement;
    if (root) {
      for (const attr of Array.from(root.attributes)) {
        if (attr.name === "xmlns") nsMap.set("", attr.value);
        else if (attr.name.startsWith("xmlns:")) nsMap.set(attr.name.slice(6), attr.value);
      }
    }
    const resolver = (prefix: string | null): string | null => nsMap.get(prefix ?? "") ?? null;
    const snapshot = parsed.doc.evaluate(
      expression,
      parsed.doc,
      resolver,
      XPathResult.ORDERED_NODE_SNAPSHOT_TYPE,
      null
    );
    const results: string[] = [];
    for (let i = 0; i < snapshot.snapshotLength; i++) {
      const node = snapshot.snapshotItem(i);
      if (node) results.push(stringifyNodeValue(node));
    }
    return { ok: true, results, count: results.length };
  } catch (e) {
    return { ok: false, error: e instanceof Error ? e.message : "invalid-xpath" };
  }
}