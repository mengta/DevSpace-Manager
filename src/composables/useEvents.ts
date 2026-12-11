import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { EventChannel } from "@/types/events";
import type { TaskProgress } from "@/types";

/** Payload of the `task://completed` event. */
export interface TaskCompletedPayload {
  task_id: string;
  status: string;
  message: string | null;
}

/** Payload of the `alert://disk-threshold` event. */
export interface DiskThresholdPayload {
  drive: string;
  free_percent: number;
}

export interface EventHandlers {
  onTaskProgress?: (p: TaskProgress) => void;
  onTaskCompleted?: (p: TaskCompletedPayload) => void;
  onDiskThreshold?: (p: DiskThresholdPayload) => void;

  onRuleTriggered?: (payload: unknown) => void;

  onRulePaused?: (payload: unknown) => void;
}

export function useEvents() {
  let unlisteners: UnlistenFn[] = [];

  async function start(handlers: EventHandlers) {
    stop();
    const subs: [string, (e: { payload: unknown }) => void][] = [];
    if (handlers.onTaskProgress) {
      subs.push([
        EventChannel.TASK_PROGRESS,
        (e) => handlers.onTaskProgress!(e.payload as TaskProgress),
      ]);
    }
    if (handlers.onTaskCompleted) {
      subs.push([
        EventChannel.TASK_COMPLETED,
        (e) => handlers.onTaskCompleted!(e.payload as TaskCompletedPayload),
      ]);
    }

    if (handlers.onRuleTriggered) {
      subs.push([
        EventChannel.RULE_TRIGGERED,
        (e) => handlers.onRuleTriggered!(e.payload),
      ]);
    }
    if (handlers.onDiskThreshold) {
      subs.push([
        EventChannel.ALERT_DISK_THRESHOLD,
        (e) => handlers.onDiskThreshold!(e.payload as DiskThresholdPayload),
      ]);
    }
    if (handlers.onRulePaused) {
      subs.push([
        EventChannel.ALERT_RULE_PAUSED,
        (e) => handlers.onRulePaused!(e.payload),
      ]);
    }
    unlisteners = await Promise.all(subs.map(([ch, fn]) => listen(ch, fn)));
  }

  function stop() {
    for (const un of unlisteners) un();
    unlisteners = [];
  }

  return { start, stop };
}