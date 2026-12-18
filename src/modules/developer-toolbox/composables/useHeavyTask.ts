import { onBeforeUnmount } from "vue";
import type { ToolboxWorkerResponse, ToolboxWorkerTask } from "../workers/protocol";

/**
 * Promise-based access to the toolbox worker. One worker per component
 * instance, terminated on unmount. Falls back to the caller on failure —
 * tasks are also runnable synchronously below the heavy threshold.
 */
export function useHeavyTask() {
  let worker: Worker | null = null;
  let seq = 0;
  const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();

  function ensureWorker(): Worker {
    if (worker) return worker;
    worker = new Worker(new URL("../workers/toolboxWorker.ts", import.meta.url), { type: "module" });
    worker.onmessage = (e: MessageEvent<ToolboxWorkerResponse>) => {
      const task = pending.get(e.data.id);
      if (!task) return;
      pending.delete(e.data.id);
      if (e.data.ok) task.resolve(e.data.payload);
      else task.reject(new Error(e.data.error ?? "worker-failed"));
    };
    worker.onerror = () => {
      // Fail everything pending; the caller falls back to sync processing.
      for (const [, task] of pending) task.reject(new Error("worker-error"));
      pending.clear();
    };
    return worker;
  }

  function run<T>(req: ToolboxWorkerTask): Promise<T> {
    const id = ++seq;
    return new Promise<T>((resolve, reject) => {
      pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
      ensureWorker().postMessage({ ...req, id } as ToolboxWorkerTask & { id: number });
    });
  }

  onBeforeUnmount(() => {
    worker?.terminate();
    worker = null;
    pending.clear();
  });

  return { run };
}