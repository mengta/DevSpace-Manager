import { describe, it, expect } from "vitest";
import {
  ToolType,
  DirType,
  MigrationMethod,
  VerifyLevel,
  TaskStatus,
  SnapshotStatus,
  MigrateState,
  HealthState,
  LogLevel,
  SourceHandling,
} from "@/types";

describe("ToolType enum", () => {
  it("has 15 tools matching Rust domain::models::ToolType", () => {
    const tools = Object.values(ToolType);
    expect(tools).toHaveLength(15);
    expect(tools).toContain("Docker");
    expect(tools).toContain("Maven");
    expect(tools).toContain("Gradle");
    expect(tools).toContain("Node");
    expect(tools).toContain("Npm");
    expect(tools).toContain("Pnpm");
    expect(tools).toContain("Python");
    expect(tools).toContain("Cargo");
    expect(tools).toContain("Wsl");
    expect(tools).toContain("HuggingFace");
    expect(tools).toContain("Go");
    expect(tools).toContain("Playwright");
    expect(tools).toContain("Uv");
    expect(tools).toContain("Yarn");
    expect(tools).toContain("Temp");
  });
});

describe("DirType enum", () => {
  it("has 3 types", () => {
    expect(Object.values(DirType)).toHaveLength(3);
    expect(DirType.Cache).toBe("Cache");
    expect(DirType.Dependency).toBe("Dependency");
    expect(DirType.Data).toBe("Data");
  });
});

describe("MigrationMethod enum", () => {
  it("has 4 methods", () => {
    expect(Object.values(MigrationMethod)).toHaveLength(4);
    expect(MigrationMethod.OfficialConfig).toBe("OfficialConfig");
    expect(MigrationMethod.Junction).toBe("Junction");
    expect(MigrationMethod.Symlink).toBe("Symlink");
    expect(MigrationMethod.FileCopy).toBe("FileCopy");
  });
});

describe("VerifyLevel enum", () => {
  it("has 2 levels", () => {
    expect(Object.values(VerifyLevel)).toHaveLength(2);
    expect(VerifyLevel.Quick).toBe("Quick");
    expect(VerifyLevel.Strict).toBe("Strict");
  });
});

describe("TaskStatus enum", () => {
  it("has 7 states matching state machine", () => {
    expect(Object.values(TaskStatus)).toHaveLength(7);
    expect(TaskStatus.Pending).toBe("Pending");
    expect(TaskStatus.Running).toBe("Running");
    expect(TaskStatus.Completed).toBe("Completed");
    expect(TaskStatus.Failed).toBe("Failed");
    expect(TaskStatus.Cancelled).toBe("Cancelled");
    expect(TaskStatus.Interrupted).toBe("Interrupted");
    expect(TaskStatus.RolledBack).toBe("RolledBack");
  });
});


describe("SnapshotStatus enum", () => {
  it("has 4 statuses", () => {
    expect(Object.values(SnapshotStatus)).toHaveLength(4);
    expect(SnapshotStatus.Active).toBe("Active");
    expect(SnapshotStatus.Used).toBe("Used");
    expect(SnapshotStatus.Corrupted).toBe("Corrupted");
    expect(SnapshotStatus.Expired).toBe("Expired");
  });
});

describe("MigrateState enum", () => {
  it("has 11 states matching migration phases", () => {
    expect(Object.values(MigrateState)).toHaveLength(11);
    expect(MigrateState.Idle).toBe("Idle");
    expect(MigrateState.Snapshotting).toBe("Snapshotting");
    expect(MigrateState.Completed).toBe("Completed");
    expect(MigrateState.Failed).toBe("Failed");
    expect(MigrateState.RolledBack).toBe("RolledBack");
  });
});

describe("HealthState enum", () => {
  it("has 3 states", () => {
    expect(Object.values(HealthState)).toHaveLength(3);
    expect(HealthState.Healthy).toBe("Healthy");
    expect(HealthState.Unhealthy).toBe("Unhealthy");
    expect(HealthState.Unknown).toBe("Unknown");
  });
});

describe("LogLevel enum", () => {
  it("has 4 levels", () => {
    expect(Object.values(LogLevel)).toHaveLength(4);
    expect(LogLevel.Debug).toBe("Debug");
    expect(LogLevel.Info).toBe("Info");
    expect(LogLevel.Warn).toBe("Warn");
    expect(LogLevel.Error).toBe("Error");
  });
});

describe("SourceHandling enum", () => {
  it("has 3 strategies", () => {
    expect(Object.values(SourceHandling)).toHaveLength(3);
    expect(SourceHandling.Keep).toBe("Keep");
    expect(SourceHandling.DeleteAfterConfirm).toBe("DeleteAfterConfirm");
    expect(SourceHandling.DeleteAndLink).toBe("DeleteAndLink");
  });
});

describe("EventChannel constants", () => {
  it("has 5 channels", async () => {
    const { EventChannel } = await import("@/types/events");
    expect(Object.values(EventChannel)).toHaveLength(5);
    expect(EventChannel.TASK_PROGRESS).toBe("task://progress");
    expect(EventChannel.TASK_COMPLETED).toBe("task://completed");
    expect(EventChannel.RULE_TRIGGERED).toBe("rule://triggered");
    expect(EventChannel.ALERT_DISK_THRESHOLD).toBe("alert://disk-threshold");
    expect(EventChannel.ALERT_RULE_PAUSED).toBe("alert://rule-paused");
  });
});