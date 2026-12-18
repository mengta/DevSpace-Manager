// Error code constants mirrored from Rust `error::AppError::code()`.
// The frontend maps these to Chinese user-facing messages.

export const ErrorCode = {
  CHECK_FAILED: "CHECK_FAILED",
  OCCUPIED: "OCCUPIED",
  INSUFFICIENT_SPACE: "INSUFFICIENT_SPACE",
  PERMISSION_DENIED: "PERMISSION_DENIED",
  FS_UNSUPPORTED: "FS_UNSUPPORTED",
  MIGRATION_FAILED: "MIGRATION_FAILED",
  VERIFY_FAILED: "VERIFY_FAILED",
  SNAPSHOT_CORRUPTED: "SNAPSHOT_CORRUPTED",
  CONFLICT: "CONFLICT",
  IO_ERROR: "IO_ERROR",
  DB_ERROR: "DB_ERROR",
  TOOL_UNHEALTHY: "TOOL_UNHEALTHY",
  SAFETY_REJECTED: "SAFETY_REJECTED",
} as const;

export type ErrorCode = (typeof ErrorCode)[keyof typeof ErrorCode];

export interface AppError {
  code: string;
  message: string;
}

/** Map an error code to a Simplified-Chinese user-facing message. */
export function describeError(err: AppError): string {
  switch (err.code as ErrorCode) {
    case ErrorCode.CHECK_FAILED:
      return `前置检查未通过：${err.message}`;
    case ErrorCode.OCCUPIED:
      return `目录被进程占用：${err.message}`;
    case ErrorCode.INSUFFICIENT_SPACE:
      return `磁盘空间不足：${err.message}`;
    case ErrorCode.PERMISSION_DENIED:
      return `权限不足，请以管理员身份重启：${err.message}`;
    case ErrorCode.FS_UNSUPPORTED:
      return `文件系统不支持该操作：${err.message}`;
    case ErrorCode.MIGRATION_FAILED:
      return `迁移失败：${err.message}`;
    case ErrorCode.VERIFY_FAILED:
      return `完整性校验失败，已自动回滚：${err.message}`;
    case ErrorCode.SNAPSHOT_CORRUPTED:
      return `回滚快照已损坏，无法回滚：${err.message}`;
    case ErrorCode.CONFLICT:
      return `存在冲突：${err.message}`;
    case ErrorCode.IO_ERROR:
      return `读写错误：${err.message}`;
    case ErrorCode.DB_ERROR:
      return `本地数据库错误：${err.message}`;
    case ErrorCode.TOOL_UNHEALTHY:
      return `开发工具不可用：${err.message}`;
    case ErrorCode.SAFETY_REJECTED:
      return `安全策略拒绝该操作：${err.message}`;
    default:
      return err.message || "未知错误";
  }
}