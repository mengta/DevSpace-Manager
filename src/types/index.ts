// Hand-written mirrors of Rust `domain::models` + `api::commands` DTOs.
// When `cargo build` runs, `ts-rs` regenerates per-type files into this
// directory; this aggregate index remains the single import surface for the UI.

export enum ToolType {
  Docker = "Docker",
  Maven = "Maven",
  Gradle = "Gradle",
  Node = "Node",
  Npm = "Npm",
  Pnpm = "Pnpm",
  Python = "Python",
  Cargo = "Cargo",
    Wsl = "Wsl",
    HuggingFace = "HuggingFace",
    Go = "Go",
    Playwright = "Playwright",
    Uv = "Uv",
    Yarn = "Yarn",
    Temp = "Temp",
}

export enum DirType {
  Cache = "Cache",
  Dependency = "Dependency",
  Data = "Data",
}

export enum ScanStatus {
  Completed = "Completed",
  Partial = "Partial",
  Timeout = "Timeout",
}

export enum ResolveSource {
  Env = "Env",
  Probed = "Probed",
  Inferred = "Inferred",
}

export enum RiskLevel {
  Safe = "Safe",
  Dependency = "Dependency",
  Data = "Data",
}

export enum CleanupItemStatus {
  Success = "Success",
  Failed = "Failed",
  Skipped = "Skipped",
}

/** Extended cleanup report (T2-03): truthful counts + shell measurement. */
export interface CleanupReport {
  mode: string;
  removed_files: number;
  removed_bytes: number;
  failed_files: number;
  output: string;
  external_interference: boolean;
  measured_before_bytes: number | null;
  measured_after_bytes: number | null;
}

/** Read-only cleanup preview (R2-01). */
export interface CleanupPreview {
  tool: ToolType;
  path: string;
  exists: boolean;
  file_count: number;
  estimated_bytes: number;
  risk_level: RiskLevel;
  allowed: boolean;
  reason: string | null;
}

/** One entry of a (batch) cleanup execution request (R2-03). */
export interface CleanupRequest {
  tool: ToolType;
  path: string | null;
  confirm: boolean;
}

/** Per-item result of a batch cleanup. */
export interface CleanupItemReport {
  tool: ToolType;
  path: string;
  status: CleanupItemStatus;
  strategy: string;
  risk_level: RiskLevel;
  report: CleanupReport | null;
  skip_reason: string | null;
}

export enum MigrationMethod {
  OfficialConfig = "OfficialConfig",
  Junction = "Junction",
  Symlink = "Symlink",
  FileCopy = "FileCopy",
}

export enum VerifyLevel {
  Quick = "Quick",
  Strict = "Strict",
}

export enum TaskStatus {
  Pending = "Pending",
  Running = "Running",
  Completed = "Completed",
  Failed = "Failed",
  Cancelled = "Cancelled",
  Interrupted = "Interrupted",
  RolledBack = "RolledBack",
}


export enum SnapshotStatus {
  Active = "Active",
  Used = "Used",
  Corrupted = "Corrupted",
  Expired = "Expired",
}

export enum MigrateState {
  Idle = "Idle",
  Snapshotting = "Snapshotting",
  Checking = "Checking",
  Copying = "Copying",
  Verifying = "Verifying",
  ConfigRewriting = "ConfigRewriting",
  SourceHandling = "SourceHandling",
  Completed = "Completed",
  RollingBack = "RollingBack",
  RolledBack = "RolledBack",
  Failed = "Failed",
}

export enum HealthState {
  Healthy = "Healthy",
  Unhealthy = "Unhealthy",
  Unknown = "Unknown",
}

export enum LogLevel {
  Debug = "Debug",
  Info = "Info",
  Warn = "Warn",
  Error = "Error",
}

export enum SourceHandling {
  Keep = "Keep",
  DeleteAfterConfirm = "DeleteAfterConfirm",
  DeleteAndLink = "DeleteAndLink",
}

export interface DiskInfo {
  drive_letter: string;
  label: string;
  total_bytes: number;
  free_bytes: number;
  file_system: string;
  is_system: boolean;
  unavailable: boolean;
}

export interface DevEnvironment {
  tool: ToolType;
  display_name: string;
  installed: boolean;
  version: string | null;
  executable_path: string | null;
  directories: ManagedDirectory[];
  health: HealthState;
  supports_official_config: boolean;
}

export interface ManagedDirectory {
  id: string;
  tool: ToolType;
  dir_type: DirType;
  path: string;
  size_bytes: number;
  installed: boolean;
  migratable: boolean;
  not_migratable_reason: string | null;
  migrated_to: string | null;
  config_key: string | null;
  /** R1-09: `null` when unresolvable (excluded from per-drive stats). */
  drive_letter: string | null;
  /** R1-11: whether the size statistics are complete. */
  scan_status: ScanStatus;
  /** R3-12: how the path was resolved. */
  resolve_source: ResolveSource;
}

/** Disk-verified outcome of a `dir_clear` run (serde snake_case). */
export type ClearStatus = "completed" | "partial" | "empty" | "link_only";

/** Result of the `dir_clear` command (T1-05). */
export interface DirClearResult {
  path: string;
  tool: ToolType;
  dir_type: DirType;
  removed_files: number;
  removed_bytes: number;
  failed_files: number;
  /** Backend-verified outcome; the UI derives button state from this. */
  status: ClearStatus;
  /** Files still under the path after the deletion (disk-verified). */
  remaining_files: number;
  /** Bytes still occupied by the path after the deletion. */
  remaining_bytes: number;
}

export interface MigrationTask {
  id: string;
  source_path: string;
  target_path: string;
  target_drive: string;
  tool: ToolType;
  method: MigrationMethod;
  verify_level: VerifyLevel;
  source_handling: SourceHandling;
  status: TaskStatus;
  state: MigrateState;
  total_bytes: number;
  processed_bytes: number;
  file_count: number;
  processed_files: number;
  speed_bps: number;
  started_at: number | null;
  finished_at: number | null;
  snapshot_id: string | null;
  error_message: string | null;
}

export interface RollbackSnapshot {
  id: string;
  task_id: string;
  tool: ToolType;
  source_path: string;
  method: MigrationMethod;
  status: SnapshotStatus;
  manifest: FileManifest;
  config_backup: ConfigBackup | null;
  created_at: number;
  used_at: number | null;
}

export interface FileManifest {
  root: string;
  entries: ManifestEntry[];
  total_bytes: number;
  file_count: number;
}

export interface ManifestEntry {
  relative_path: string;
  size: number;
  sha256: string | null;
  is_dir: boolean;
}

export interface ConfigBackup {
  tool: ToolType;
  files: ConfigFileBackup[];
}

export interface ConfigFileBackup {
  path: string;
  original_content: string;
  rewritten: boolean;
}


export interface DiskStrategy {
  default_target_drive: string | null;
  default_method: MigrationMethod;
  default_verify_level: VerifyLevel;
  alert_threshold_percent: number;
  snapshot_retention: number;
  log_level: LogLevel;
  log_retention_days: number;
  dashboard_refresh_seconds: number;
  scan_timeout_seconds: number;
  deep_scan_enabled: boolean;
  excluded_paths: string[];
  protected_paths: string[];
  snapshot_enabled: boolean;
  /** R3-01: extra discovery roots beyond the fixed five. */
  discovery_roots: string[];
  /** Q2: minimum size for an unknown directory to be listed (default 1 GB). */
  discovery_unknown_threshold_bytes: number;
  /** Q2: how many largest subdirectories to show (default 10). */
  discovery_top_subdirs: number;
  /** Q3: discovery scan concurrency limit (default 4, max 8). */
  discovery_max_concurrency: number;
}

export interface AdminStatus {
  is_admin: boolean;
  can_symlink: boolean;
}

export interface AppMeta {
  version: string;
  license: string;
  project_url: string;
}

export interface VerifyReport {
  passed: boolean;
  level: VerifyLevel;
  mismatches: VerifyMismatch[];
}

export interface VerifyMismatch {
  relative_path: string;
  source_size: number;
  target_size: number;
  source_hash: string | null;
  target_hash: string | null;
}

export interface TaskProgress {
  task_id: string;
  state: MigrateState;
  processed_bytes: number;
  total_bytes: number;
  processed_files: number;
  file_count: number;
  speed_bps: number;
}


// ─────────────── DTOs from api::commands ───────────────

export interface MigrateRequest {
  source_path: string;
  target_drive: string;
  target_path?: string | null;
  tool: ToolType;
  method: MigrationMethod;
  verify_level: VerifyLevel;
  source_handling: SourceHandling;
}

export interface PrecheckReport {
  passed: boolean;
  items: PrecheckItem[];
}

export interface PrecheckItem {
  key: string;
  passed: boolean;
  reason: string | null;
}

export interface OccupyingProcessInfo {
  pid: number;
  name: string;
  executable: string;
}

export interface TaskFilter {
  status: TaskStatus | null;
  tool: ToolType | null;
  limit: number | null;
}

export interface TaskLogEntry {
  ts: number;
  phase: string;
  level: string;
  message: string;
}


export interface DashboardOverview {
  disks: DiskInfo[];
  env_usage: EnvUsage[];
  releasable_bytes: number;
  freed_bytes_total: number;
  recent_tasks: MigrationTask[];
  alerts: string[];
}

export interface EnvUsage {
  tool: ToolType;
  size_bytes: number;
}

export interface MigrationSuggestion {
  directory_id: string;
  tool: ToolType;
  source_path: string;
  size_bytes: number;
  target_drive: string;
  method: MigrationMethod;
  releasable_bytes: number;
}