/**
 * Toolbox heavy-computation worker: keeps large JSON/diff work off the UI
 * thread. Pure text processing only — no DOM, no storage, no network.
 */
import type { ToolboxWorkerRequest, ToolboxWorkerResponse } from "./protocol";
import { formatJson, minifyJson, parseJson } from "../tools/json/jsonUtils";
import { diffLines } from "../tools/diff/diffUtils";

self.onmessage = (e: MessageEvent<ToolboxWorkerRequest>): void => {
  const req = e.data;
  const respond = (payload: unknown): void => {
    const msg: ToolboxWorkerResponse = { id: req.id, ok: true, payload };
    (self as unknown as Worker).postMessage(msg);
  };
  const fail = (error: string): void => {
    const msg: ToolboxWorkerResponse = { id: req.id, ok: false, error };
    (self as unknown as Worker).postMessage(msg);
  };

  try {
    switch (req.kind) {
      case "json-format":
        respond(formatJson(req.input, req.indent ?? 2));
        break;
      case "json-minify":
        respond(minifyJson(req.input));
        break;
      case "json-validate":
        respond(parseJson(req.input));
        break;
      case "diff-lines":
        respond(diffLines(req.left, req.right));
        break;
      default:
        fail("unknown-request");
    }
  } catch (err) {
    fail(err instanceof Error ? err.message : String(err));
  }
};