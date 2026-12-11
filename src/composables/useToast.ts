import { ref, readonly } from "vue";

export type ToastType = "info" | "success" | "warning" | "error";

export interface ToastItem {
  id: number;
  type: ToastType;
  message: string;
}

const toasts = ref<ToastItem[]>([]);
let seq = 0;

function push(type: ToastType, message: string, duration = 4000) {
  const id = ++seq;
  toasts.value.push({ id, type, message });
  if (duration > 0) {
    setTimeout(() => remove(id), duration);
  }
  return id;
}

function remove(id: number) {
  const idx = toasts.value.findIndex((t) => t.id === id);
  if (idx >= 0) toasts.value.splice(idx, 1);
}

function clear() {
  toasts.value = [];
}

export function useToast() {
  return {
    toasts: readonly(toasts),
    info: (msg: string, d?: number) => push("info", msg, d),
    success: (msg: string, d?: number) => push("success", msg, d),
    warning: (msg: string, d?: number) => push("warning", msg, d),
    error: (msg: string, d?: number) => push("error", msg, d),
    remove,
    clear,
  };
}