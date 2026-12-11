// Event channel names mirrored from Rust `api::events`.
export const EventChannel = {
  TASK_PROGRESS: "task://progress",
  TASK_COMPLETED: "task://completed",

  RULE_TRIGGERED: "rule://triggered",
  ALERT_DISK_THRESHOLD: "alert://disk-threshold",
  ALERT_RULE_PAUSED: "alert://rule-paused",
} as const;

export type EventChannel = (typeof EventChannel)[keyof typeof EventChannel];