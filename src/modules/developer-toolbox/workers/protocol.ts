/** Message protocol shared by the toolbox worker and useHeavyTask (types only). */

export type ToolboxWorkerRequest =
  | { id: number; kind: "json-format"; input: string; indent?: number }
  | { id: number; kind: "json-minify"; input: string }
  | { id: number; kind: "json-validate"; input: string }
  | { id: number; kind: "diff-lines"; left: string; right: string };

/** Distributive Omit — keeps the union shape after dropping `id`. */
type WithoutId<T> = T extends { id: number } ? Omit<T, "id"> : never;
export type ToolboxWorkerTask = WithoutId<ToolboxWorkerRequest>;

export interface ToolboxWorkerResponse {
  id: number;
  ok: boolean;
  payload?: unknown;
  error?: string;
}