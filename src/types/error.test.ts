import { describe, it, expect } from "vitest";
import { ErrorCode, describeError, type AppError } from "@/types/error";

describe("ErrorCode", () => {
  it("has 13 error codes", () => {
    const codes = Object.values(ErrorCode);
    expect(codes).toHaveLength(13);
    expect(ErrorCode.SAFETY_REJECTED).toBe("SAFETY_REJECTED");
  });

  it("codes are uppercase with underscores", () => {
    for (const code of Object.values(ErrorCode)) {
      expect(code).toMatch(/^[A-Z_]+$/);
    }
  });

  it("all codes are unique", () => {
    const codes = Object.values(ErrorCode);
    expect(new Set(codes).size).toBe(codes.length);
  });
});

describe("describeError", () => {
  function makeError(code: string, message: string): AppError {
    return { code, message };
  }

  it("maps CHECK_FAILED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.CHECK_FAILED, "test"));
    expect(msg).toContain("前置检查未通过");
    expect(msg).toContain("test");
  });

  it("maps OCCUPIED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.OCCUPIED, "docker"));
    expect(msg).toContain("目录被进程占用");
    expect(msg).toContain("docker");
  });

  it("maps INSUFFICIENT_SPACE to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.INSUFFICIENT_SPACE, "need 1GB"));
    expect(msg).toContain("磁盘空间不足");
  });

  it("maps PERMISSION_DENIED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.PERMISSION_DENIED, "admin required"));
    expect(msg).toContain("权限不足");
    expect(msg).toContain("管理员");
  });

  it("maps FS_UNSUPPORTED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.FS_UNSUPPORTED, "FAT32"));
    expect(msg).toContain("文件系统不支持");
  });

  it("maps MIGRATION_FAILED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.MIGRATION_FAILED, "copy error"));
    expect(msg).toContain("迁移失败");
  });

  it("maps VERIFY_FAILED to Chinese with rollback note", () => {
    const msg = describeError(makeError(ErrorCode.VERIFY_FAILED, "hash mismatch"));
    expect(msg).toContain("完整性校验失败");
    expect(msg).toContain("已自动回滚");
  });

  it("maps SNAPSHOT_CORRUPTED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.SNAPSHOT_CORRUPTED, "file missing"));
    expect(msg).toContain("回滚快照已损坏");
  });

  it("maps CONFLICT to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.CONFLICT, "path exists"));
    expect(msg).toContain("存在冲突");
  });

  it("maps IO_ERROR to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.IO_ERROR, "disk full"));
    expect(msg).toContain("读写错误");
  });

  it("maps DB_ERROR to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.DB_ERROR, "locked"));
    expect(msg).toContain("本地数据库错误");
  });

  it("maps TOOL_UNHEALTHY to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.TOOL_UNHEALTHY, "docker not running"));
    expect(msg).toContain("开发工具不可用");
  });

  it("maps SAFETY_REJECTED to Chinese", () => {
    const msg = describeError(makeError(ErrorCode.SAFETY_REJECTED, "WSL data dir"));
    expect(msg).toContain("安全策略拒绝");
    expect(msg).toContain("WSL data dir");
  });

  it("falls back to message for unknown code", () => {
    const msg = describeError(makeError("UNKNOWN_CODE", "something"));
    expect(msg).toBe("something");
  });

  it("falls back to default text for empty message", () => {
    const msg = describeError(makeError("UNKNOWN_CODE", ""));
    expect(msg).toBe("未知错误");
  });
});