use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Supported development tools (9 categories).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum ToolType {
    Docker,
    Maven,
    Gradle,
    Node,
    Npm,
    Pnpm,
    Python,
    Cargo,
    /// Windows Subsystem for Linux.
    Wsl,
    /// Hugging Face model cache (cleanup-only).
    HuggingFace,
    /// Go module cache.
    Go,
    /// Playwright browser cache.
    Playwright,
    /// uv (Python) cache.
    Uv,
    /// Yarn cache.
    Yarn,
    /// System temp directory (cleanup-only).
    Temp,
}

/// Classification of a managed directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum DirType {
    Cache,
    Dependency,
    Data,
}

/// Completeness of a directory size scan (R1-11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum ScanStatus {
    /// All entries were visited and counted.
    #[default]
    Completed,
    /// Some entries failed to read (permission errors etc.); the size is a
    /// lower bound.
    Partial,
    /// The scan hit the time limit; the size is the partial total collected
    /// so far, never 0-pretending-unknown.
    Timeout,
}

/// How a tool directory path was resolved (R3-12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum ResolveSource {
    /// Resolved from a user-set environment variable.
    Env,
    /// Resolved by probing the tool itself (e.g. `pnpm store path`).
    Probed,
    /// Fell back to the built-in default path (best-effort guess).
    #[default]
    Inferred,
}

/// Cleanup risk tier (R2-05). Defaults derive from DirType; spec `risk`
/// may upgrade (Dependency → Data) but never downgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum RiskLevel {
    /// Rebuildable cache (npm cache, pip cache…): clears with one confirm.
    Safe,
    /// Dependencies (Maven repository…): needs a strong confirmation.
    Dependency,
    /// Tool data (WSL/Docker): never cleaned.
    Data,
}

/// Read-only cleanup preview (R2-01, T2-04): what WOULD be cleaned, never
/// touching the directory itself.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct CleanupPreview {
    pub tool: ToolType,
    /// Target directory the preview was computed for.
    pub path: String,
    pub exists: bool,
    pub file_count: u64,
    pub estimated_bytes: u64,
    pub risk_level: RiskLevel,
    /// `false` for data-level dirs, missing dirs and rejected paths.
    pub allowed: bool,
    /// Prohibition / rejection reason, when `allowed` is false.
    pub reason: Option<String>,
}

/// Resolution details of one tool directory (R3-12): final path + source
/// label for the frontend 「已探测/推断」 badges.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct ResolvedDirInfo {
    pub dir_type: DirType,
    pub path: String,
    pub source: ResolveSource,
    pub exists: bool,
    pub probe_id: Option<String>,
}

/// Discovery result category (R3-03, design 2.1.3-D priority table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum DiscoverCategory {
    /// Known tool cache dir (DirType::Cache hit) — cleanable.
    CleanableCache,
    /// Known tool dependency dir (DirType::Dependency hit).
    MigratableDependency,
    /// Known tool data dir, or a mixed-content ancestor (decision 8).
    ManualJudgment,
    /// Unknown directory ≥ threshold (Q2: 1 GB) — always "needs judgment".
    UnknownLarge,
}

/// One subdirectory aggregate shown in unknown-dir details (R3-04).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct SubDirStat {
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

/// Per-root aggregate of the discovery scan (R3-02).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct RootStat {
    pub root: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub status: ScanStatus,
}

/// One discovered directory (L1 under a root) with its classification.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DiscoveredDirectory {
    pub path: String,
    pub root: String,
    pub category: DiscoverCategory,
    pub size_bytes: u64,
    pub file_count: u64,
    pub max_mtime: Option<i64>,
    pub scan_status: ScanStatus,
    pub matched_tool: Option<ToolType>,
    /// Largest subdirectories (size desc, ≤ discovery_top_subdirs).
    pub top_subdirs: Vec<SubDirStat>,
}

/// Full report of one discovery session (R3-03/R3-07).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DiscoveryReport {
    pub session_id: String,
    /// Overall status: Partial when cancelled or any root incomplete.
    pub status: ScanStatus,
    pub roots: Vec<RootStat>,
    pub directories: Vec<DiscoveredDirectory>,
    pub incomplete_paths: Vec<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

/// One entry of a (batch) cleanup execution request (R2-03, T2-05).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct CleanupRequest {
    pub tool: ToolType,
    /// Explicit target directory; `None` = the tool's Cache-type dirs.
    #[serde(default)]
    pub path: Option<String>,
    /// Dependency-level items require `confirm=true` (R1-06).
    #[serde(default)]
    pub confirm: bool,
}

/// Per-item result of a batch cleanup (R2-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum CleanupItemStatus {
    Success,
    Failed,
    Skipped,
}

/// Report for one cleanup item; failures/skips never abort the batch.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct CleanupItemReport {
    pub tool: ToolType,
    pub path: String,
    pub status: CleanupItemStatus,
    /// Strategy descriptor, e.g. `delete_stale (>30d)` or `shell:npm_cache_clean`.
    pub strategy: String,
    pub risk_level: RiskLevel,
    /// Present for Success (and Failed when the failure happened mid-run).
    pub report: Option<crate::domain::cleanup::CleanupReport>,
    /// Why the item was skipped / why it failed.
    pub skip_reason: Option<String>,
}

/// Migration strategies. Ordered by preference when recommendable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum MigrationMethod {
    /// Rewrite the tool's official config to point at the new path.
    OfficialConfig,
    /// NTFS junction point (directory-only, no admin needed).
    Junction,
    /// Symbolic link (requires admin or developer mode).
    Symlink,
    /// Plain file copy without redirection.
    FileCopy,
}

/// Integrity verification strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum VerifyLevel {
    /// Compare file count and per-file sizes only.
    Quick,
    /// Compare SHA-256 hashes of every file.
    Strict,
}

/// Lifecycle states of a migration task (7 states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
    RolledBack,
}


/// Snapshot lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum SnapshotStatus {
    Active,
    Used,
    Corrupted,
    Expired,
}

/// Fine-grained migration execution phase (for progress reporting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum MigrateState {
    Idle,
    Snapshotting,
    Checking,
    Copying,
    Verifying,
    ConfigRewriting,
    SourceHandling,
    Completed,
    RollingBack,
    RolledBack,
    Failed,
}

/// Health check result for a development tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum HealthState {
    Healthy,
    Unhealthy,
    Unknown,
}

/// Log severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// How to handle the source directory after a successful migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub enum SourceHandling {
    /// Keep the source untouched (default, safest).
    Keep,
    /// Delete the source after explicit user confirmation.
    DeleteAfterConfirm,
    /// Delete the source and create a link pointing to the new location.
    DeleteAndLink,
}

/// A disk volume visible to the system.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DiskInfo {
    pub drive_letter: String,
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub file_system: String,
    pub is_system: bool,
    pub unavailable: bool,
}

/// A detected development environment (one per installed tool).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DevEnvironment {
    pub tool: ToolType,
    pub display_name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub executable_path: Option<String>,
    pub directories: Vec<ManagedDirectory>,
    pub health: HealthState,
    pub supports_official_config: bool,
}

/// A single managed directory belonging to a tool.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct ManagedDirectory {
    pub id: String,
    pub tool: ToolType,
    pub dir_type: DirType,
    pub path: String,
    pub size_bytes: u64,
    pub installed: bool,
    pub migratable: bool,
    pub not_migratable_reason: Option<String>,
    pub migrated_to: Option<String>,
    pub config_key: Option<String>,
    /// Drive letter the directory currently lives on (R1-09). `None` when the
    /// path does not look like `X:\...` or the value has not been backfilled.
    pub drive_letter: Option<String>,
    /// Whether the size statistics are complete (R1-11).
    #[serde(default)]
    pub scan_status: ScanStatus,
    /// How the path was resolved (R3-12).
    #[serde(default)]
    pub resolve_source: ResolveSource,
}

/// A migration task record.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct MigrationTask {
    pub id: String,
    pub source_path: String,
    pub target_path: String,
    pub target_drive: String,
    pub tool: ToolType,
    pub method: MigrationMethod,
    pub verify_level: VerifyLevel,
    pub source_handling: SourceHandling,
    pub status: TaskStatus,
    pub state: MigrateState,
    pub total_bytes: u64,
    pub processed_bytes: u64,
    pub file_count: u64,
    pub processed_files: u64,
    pub speed_bps: u64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub snapshot_id: Option<String>,
    pub error_message: Option<String>,
}

/// A rollback snapshot taken before a migration.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct RollbackSnapshot {
    pub id: String,
    pub task_id: String,
    pub tool: ToolType,
    pub source_path: String,
    pub method: MigrationMethod,
    pub status: SnapshotStatus,
    pub manifest: FileManifest,
    pub config_backup: Option<ConfigBackup>,
    pub created_at: i64,
    pub used_at: Option<i64>,
}

/// Manifest of files captured before migration (for verification & rollback).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct FileManifest {
    pub root: String,
    pub entries: Vec<ManifestEntry>,
    pub total_bytes: u64,
    pub file_count: u64,
}

/// One entry in a file manifest.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct ManifestEntry {
    pub relative_path: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub is_dir: bool,
}

/// Backup of original tool config files before rewriting.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct ConfigBackup {
    pub tool: ToolType,
    pub files: Vec<ConfigFileBackup>,
}

/// One backed-up config file.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct ConfigFileBackup {
    pub path: String,
    pub original_content: String,
    pub rewritten: bool,
}


/// Disk strategy & global settings persisted to settings.json.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DiskStrategy {
    pub default_target_drive: Option<String>,
    pub default_method: MigrationMethod,
    pub default_verify_level: VerifyLevel,
    pub alert_threshold_percent: u8,
    pub snapshot_retention: u32,
    pub log_level: LogLevel,
    pub log_retention_days: u32,
    pub dashboard_refresh_seconds: u32,
    pub scan_timeout_seconds: u32,
    pub deep_scan_enabled: bool,
    pub excluded_paths: Vec<String>,
    pub protected_paths: Vec<String>,
    pub snapshot_enabled: bool,
    /// Extra roots for the discovery scan, in addition to the fixed five (R3-01).
    #[serde(default)]
    pub discovery_roots: Vec<String>,
    /// Minimum size for an unknown directory to be listed (Q2: default 1 GB).
    #[serde(default = "default_discovery_unknown_threshold_bytes")]
    pub discovery_unknown_threshold_bytes: u64,
    /// How many largest subdirectories to show for an unknown dir (Q2: 10).
    #[serde(default = "default_discovery_top_subdirs")]
    pub discovery_top_subdirs: u32,
    /// Discovery scan concurrency limit, clamped to 1..=8 (Q3: default 4).
    #[serde(default = "default_discovery_max_concurrency")]
    pub discovery_max_concurrency: u32,
}

fn default_discovery_unknown_threshold_bytes() -> u64 {
    1024 * 1024 * 1024 // 1 GB
}

fn default_discovery_top_subdirs() -> u32 {
    10
}

fn default_discovery_max_concurrency() -> u32 {
    4
}

impl Default for DiskStrategy {
    fn default() -> Self {
        Self {
            default_target_drive: None,
            default_method: MigrationMethod::Junction,
            default_verify_level: VerifyLevel::Quick,
            alert_threshold_percent: 15,
            snapshot_retention: 50,
            log_level: LogLevel::Info,
            log_retention_days: 30,
            dashboard_refresh_seconds: 30,
            scan_timeout_seconds: 60,
            deep_scan_enabled: false,
            excluded_paths: Vec::new(),
            protected_paths: default_protected_paths(),
            snapshot_enabled: true,
            discovery_roots: Vec::new(),
            discovery_unknown_threshold_bytes: default_discovery_unknown_threshold_bytes(),
            discovery_top_subdirs: default_discovery_top_subdirs(),
            discovery_max_concurrency: default_discovery_max_concurrency(),
        }
    }
}

/// Extract the drive letter from an `X:\...`-shaped path, uppercased (R1-09).
/// Returns `None` for relative paths, UNC paths and other drive-less forms.
pub fn drive_letter_of(path: &str) -> Option<String> {
    let b = path.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        Some((b[0] as char).to_ascii_uppercase().to_string())
    } else {
        None
    }
}

/// Default protected paths (system critical + user documents).
pub fn default_protected_paths() -> Vec<String> {    vec![
        "C:\\Windows".to_string(),
        "C:\\Program Files".to_string(),
        "C:\\Program Files (x86)".to_string(),
        "C:\\ProgramData".to_string(),
    ]
}

/// Admin privilege status.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct AdminStatus {
    pub is_admin: bool,
    pub can_symlink: bool,
}

/// Application metadata.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct AppMeta {
    pub version: String,
    pub license: String,
    pub project_url: String,
}

/// Verification report produced by a VerifyStrategy.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct VerifyReport {
    pub passed: bool,
    pub level: VerifyLevel,
    pub mismatches: Vec<VerifyMismatch>,
}

/// One verification mismatch.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct VerifyMismatch {
    pub relative_path: String,
    pub source_size: u64,
    pub target_size: u64,
    pub source_hash: Option<String>,
    pub target_hash: Option<String>,
}

/// Progress event payload for `task://progress`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct TaskProgress {
    pub task_id: String,
    pub state: MigrateState,
    pub processed_bytes: u64,
    pub total_bytes: u64,
    pub processed_files: u64,
    pub file_count: u64,
    pub speed_bps: u64,
}


/// Aggregated dashboard overview (disks + usage + recent tasks + alerts).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DashboardOverview {
    pub disks: Vec<DiskInfo>,
    pub env_usage: Vec<EnvUsage>,
    pub releasable_bytes: u64,
    /// Cumulative bytes migrated successfully, shown as "total freed".
    pub freed_bytes_total: u64,
    pub recent_tasks: Vec<MigrationTask>,
    pub alerts: Vec<String>,
}

/// Per-tool disk usage on the dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct EnvUsage {
    pub tool: ToolType,
    pub size_bytes: u64,
}

/// Disk-verified outcome classification of a `dir_clear` run. The frontend
/// derives button visibility from this — never from the pre-delete state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
#[serde(rename_all = "snake_case")]
pub enum ClearStatus {
    /// Every file removed; only deletable files were involved.
    Completed,
    /// Some files failed to delete (locked by a process / read-only) —
    /// a partial success that must NOT be reported as fully cleared.
    Partial,
    /// The path did not exist before the call — treated as already cleared.
    Empty,
    /// The path was a junction/symlink; only the link itself was removed
    /// (the real migration target stays untouched).
    LinkOnly,
}

/// Result of a `dir_clear` command (T1-05): structured instead of a text
/// summary so the frontend can surface per-file failures (R1-12).
///
/// `remaining_*` is a DISK-VERIFIED residue count taken after the deletion —
/// the UI must trust it over any cached size (R-状态同步: 展示大小=实际占用).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct DirClearResult {
    /// Normalized path the deletion actually ran on.
    pub path: String,
    pub tool: ToolType,
    pub dir_type: DirType,
    pub removed_files: u64,
    pub removed_bytes: u64,
    pub failed_files: u64,
    pub status: ClearStatus,
    /// Files still under the path after the deletion (0 when fully cleared).
    pub remaining_files: u64,
    /// Bytes still occupied by the path after the deletion.
    pub remaining_bytes: u64,
}

/// A migration suggestion surfaced by onboarding.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../src/types/")]
pub struct MigrationSuggestion {
    pub directory_id: String,
    pub tool: ToolType,
    pub source_path: String,
    pub size_bytes: u64,
    pub target_drive: String,
    pub method: MigrationMethod,
    pub releasable_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_type_serde_roundtrip() {
        let json = serde_json::to_string(&ToolType::Docker).unwrap();
        let back: ToolType = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ToolType::Docker);
    }

    #[test]
    fn task_status_has_seven_variants() {
        let all = vec![
            TaskStatus::Pending, TaskStatus::Running, TaskStatus::Completed,
            TaskStatus::Failed, TaskStatus::Cancelled, TaskStatus::Interrupted,
            TaskStatus::RolledBack,
        ];
        let codes: Vec<String> = all.iter().map(|s| serde_json::to_string(s).unwrap()).collect();
        assert_eq!(codes.len(), 7);
        assert_eq!(codes.iter().filter(|c| c == &"\"Pending\"").count(), 1);
    }

    #[test]
    fn disk_strategy_defaults() {
        let s = DiskStrategy::default();
        assert_eq!(s.alert_threshold_percent, 15);
        assert_eq!(s.snapshot_retention, 50);
        assert!(s.snapshot_enabled);
        assert!(!s.protected_paths.is_empty());
    }

    #[test]
    fn all_enums_serde_roundtrip() {
        // ToolType
        for tool in [ToolType::Docker, ToolType::Maven, ToolType::Gradle, ToolType::Node,
            ToolType::Npm, ToolType::Pnpm, ToolType::Python, ToolType::Cargo, ToolType::Wsl,
            ToolType::HuggingFace, ToolType::Go, ToolType::Playwright, ToolType::Uv,
            ToolType::Yarn, ToolType::Temp] {
            let j = serde_json::to_string(&tool).unwrap();
            let back: ToolType = serde_json::from_str(&j).unwrap();
            assert_eq!(back, tool);
        }
        // DirType
        for dt in [DirType::Cache, DirType::Dependency, DirType::Data] {
            let j = serde_json::to_string(&dt).unwrap();
            let back: DirType = serde_json::from_str(&j).unwrap();
            assert_eq!(back, dt);
        }
        // MigrationMethod
        for m in [MigrationMethod::OfficialConfig, MigrationMethod::Junction,
            MigrationMethod::Symlink, MigrationMethod::FileCopy] {
            let j = serde_json::to_string(&m).unwrap();
            let back: MigrationMethod = serde_json::from_str(&j).unwrap();
            assert_eq!(back, m);
        }
        // VerifyLevel
        for v in [VerifyLevel::Quick, VerifyLevel::Strict] {
            let j = serde_json::to_string(&v).unwrap();
            let back: VerifyLevel = serde_json::from_str(&j).unwrap();
            assert_eq!(back, v);
        }
        // SnapshotStatus
        for s in [SnapshotStatus::Active, SnapshotStatus::Used, SnapshotStatus::Corrupted, SnapshotStatus::Expired] {
            let j = serde_json::to_string(&s).unwrap();
            let back: SnapshotStatus = serde_json::from_str(&j).unwrap();
            assert_eq!(back, s);
        }
        // HealthState
        for h in [HealthState::Healthy, HealthState::Unhealthy, HealthState::Unknown] {
            let j = serde_json::to_string(&h).unwrap();
            let back: HealthState = serde_json::from_str(&j).unwrap();
            assert_eq!(back, h);
        }
        // LogLevel
        for l in [LogLevel::Debug, LogLevel::Info, LogLevel::Warn, LogLevel::Error] {
            let j = serde_json::to_string(&l).unwrap();
            let back: LogLevel = serde_json::from_str(&j).unwrap();
            assert_eq!(back, l);
        }
        // SourceHandling
        for sh in [SourceHandling::Keep, SourceHandling::DeleteAfterConfirm, SourceHandling::DeleteAndLink] {
            let j = serde_json::to_string(&sh).unwrap();
            let back: SourceHandling = serde_json::from_str(&j).unwrap();
            assert_eq!(back, sh);
        }
    }

    #[test]
    fn migrate_state_has_eleven_variants() {
        let all = vec![
            MigrateState::Idle, MigrateState::Snapshotting, MigrateState::Checking,
            MigrateState::Copying, MigrateState::Verifying, MigrateState::ConfigRewriting,
            MigrateState::SourceHandling, MigrateState::Completed, MigrateState::RollingBack,
            MigrateState::RolledBack, MigrateState::Failed,
        ];
        let codes: Vec<String> = all.iter().map(|s| serde_json::to_string(s).unwrap()).collect();
        assert_eq!(codes.len(), 11);
        // All unique
        assert_eq!(codes.iter().collect::<std::collections::HashSet<_>>().len(), 11);
    }

    #[test]

    fn migration_task_serde_roundtrip() {
        let task = MigrationTask {
            id: "task-001".into(),
            source_path: "C:\\cache".into(),
            target_path: "D:\\cache".into(),
            target_drive: "D:".into(),
            tool: ToolType::Docker,
            method: MigrationMethod::Junction,
            verify_level: VerifyLevel::Quick,
            source_handling: SourceHandling::Keep,
            status: TaskStatus::Pending,
            state: MigrateState::Idle,
            total_bytes: 1024,
            processed_bytes: 0,
            file_count: 10,
            processed_files: 0,
            speed_bps: 0,
            started_at: None,
            finished_at: None,
            snapshot_id: None,
            error_message: None,
        };
        let j = serde_json::to_string(&task).unwrap();
        let back: MigrationTask = serde_json::from_str(&j).unwrap();
        assert_eq!(back.id, "task-001");
        assert_eq!(back.tool, ToolType::Docker);
        assert_eq!(back.status, TaskStatus::Pending);
    }

    #[test]
    fn default_protected_paths_contains_system() {
        let paths = default_protected_paths();
        assert!(paths.iter().any(|p| p.contains("Windows")));
        assert!(paths.iter().any(|p| p.contains("Program Files")));
    }
}