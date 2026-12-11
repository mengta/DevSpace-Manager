
use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use crate::api::events::EventEmitter;
use crate::domain::models::*;
use crate::error::{AppError, AppResult};

/// Shared application state injected into every command.
pub struct AppState {
    pub settings: parking_lot::RwLock<DiskStrategy>,
    pub db: parking_lot::Mutex<rusqlite::Connection>,
    pub emitter: EventEmitter,
}

impl AppState {
    pub fn new(emitter: EventEmitter) -> Self {
        let settings = crate::infra::store::json::load_sync().unwrap_or_default();
        let db = crate::infra::store::sqlite::open_db().unwrap_or_else(|e| {
            tracing::error!("failed to open db in AppState: {e}");
            panic!("database unavailable")
        });
        Self {
            settings: parking_lot::RwLock::new(settings),
            db: parking_lot::Mutex::new(db),
            emitter,
        }
    }
}

// ───────────────────────── system ─────────────────────────

#[tauri::command]
pub async fn system_check_admin() -> AppResult<AdminStatus> {
    Ok(crate::infra::winapi::privilege::check_admin())
}

#[tauri::command]
pub async fn system_restart_as_admin() -> AppResult<()> {
    crate::infra::winapi::privilege::restart_as_admin()
}

#[tauri::command]
pub async fn system_list_disks() -> AppResult<Vec<DiskInfo>> {
    crate::infra::winapi::disk::list_disks()
}

#[tauri::command]
pub async fn system_app_meta() -> AppResult<AppMeta> {
    Ok(AppMeta {
        version: env!("CARGO_PKG_VERSION").to_string(),
        license: "MIT".to_string(),
        project_url: "https://github.com/devspace-manager/devspace-manager".to_string(),
    })
}

// ───────────────────────── scan ─────────────────────────

#[tauri::command]
pub async fn scan_default(state: State<'_, Arc<AppState>>) -> AppResult<Vec<DevEnvironment>> {
    let timeout = state.settings.read().scan_timeout_seconds as u64;
    let envs = crate::domain::scanner::default_scan::scan_default(timeout).await?;
    {
        let conn = state.db.lock();
        crate::services::scan::cache_scan(&conn, &envs)?;
    }
    Ok(envs)
}

#[tauri::command]

pub async fn scan_get_cached(state: State<'_, Arc<AppState>>) -> AppResult<Option<Vec<DevEnvironment>>> {
    let conn = state.db.lock();
    crate::services::scan::get_cached(&conn)
}

#[tauri::command]
pub async fn scan_refresh(state: State<'_, Arc<AppState>>) -> AppResult<Vec<DevEnvironment>> {
    let timeout = state.settings.read().scan_timeout_seconds as u64;
    let envs = crate::domain::scanner::default_scan::scan_default(timeout).await?;
    {
        let conn = state.db.lock();
        crate::services::scan::cache_scan(&conn, &envs)?;
    }
    Ok(envs)
}


/// Guess the owning tool from a source path (used when the UI omits `tool`).
fn guess_tool(path: &str) -> ToolType {
    let p = path.to_lowercase();
    if p.contains("\\.m2") {
        ToolType::Maven
    } else if p.contains("\\.gradle") {
        ToolType::Gradle
    } else if p.contains("pnpm") {
        ToolType::Pnpm
    } else if p.contains("npm-cache") || p.contains("\\.npm") {
        ToolType::Npm
    } else if p.contains("\\.cargo") {
        ToolType::Cargo
    } else if p.contains("python") || p.contains("\\.venv") || p.contains("pip") {
        ToolType::Python
    } else if p.contains("docker") {
        ToolType::Docker
    } else if p.contains("wsl") {
        ToolType::Wsl
    } else if p.contains("node_modules") || p.contains("\\.node") {
        ToolType::Node
    } else {
        ToolType::Docker
    }
}

// ───────────────────────── migrate ─────────────────────────

#[tauri::command]
pub async fn migrate_precheck(
    state: State<'_, Arc<AppState>>,
    source_path: String,
    target_drive: String,
    method: MigrationMethod,
) -> AppResult<PrecheckReport> {
    let source = PathBuf::from(&source_path);
    let (file_count, size) = crate::infra::fs::walk::count_and_size(&source)?;
    let _ = file_count;
    let disk = crate::infra::winapi::disk::list_disks()?
        .into_iter()
        .find(|d| d.drive_letter.eq_ignore_ascii_case(&target_drive))
        .ok_or_else(|| AppError::CheckFailed(format!("目标磁盘不存在: {}", target_drive)))?;
    let status = crate::infra::winapi::privilege::check_admin();
    let protected = state.settings.read().protected_paths.clone();
    let tool = guess_tool(&source_path);
    let report = crate::services::migrate::precheck(
        &source,
        &disk,
        method,
        tool,
        size,
        &protected,
        status.can_symlink,
        status.is_admin,
    )?;
    Ok(PrecheckReport {
        passed: report.passed,
        items: report
            .items
            .into_iter()
            .map(|i| PrecheckItem {
                key: i.key.to_string(),
                passed: i.passed,
                reason: i.reason,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn migrate_detect_occupancy(
    source_path: String,
) -> AppResult<Vec<OccupyingProcessInfo>> {
    let path = PathBuf::from(&source_path);
    let holders = crate::infra::winapi::process::list_holders(&path)?;
    Ok(holders
        .into_iter()
        .map(|p| OccupyingProcessInfo {
            pid: p.pid,
            name: p.name,
            executable: p.executable,
        })
        .collect())
}

#[tauri::command]
pub async fn migrate_kill_processes(pids: Vec<u32>) -> AppResult<()> {
    for pid in pids {
        crate::infra::winapi::process::kill_process(pid)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn migrate_start(
    state: State<'_, Arc<AppState>>,
    request: MigrateRequest,
) -> AppResult<String> {
    // Spec red line: one source directory can only host one migration at a
    // time. Acquiring here — before returning the task id — surfaces a
    // conflict to the UI immediately instead of failing silently in the
    // background. The guard is released when the background saga ends.
    let source_guard = crate::services::task::acquire(&request.source_path)?;
    let app = state.inner().clone();
    let task_id = uuid::Uuid::new_v4().to_string();
    let tid = task_id.clone();
    // Run the Saga in the background so the UI receives live progress events
    // instead of seeing 100% only after everything already finished.
    tauri::async_runtime::spawn(async move {
        let r = tauri::async_runtime::spawn_blocking(move || {
            let _source_guard = source_guard;
            let source = PathBuf::from(&request.source_path);
            // Drive letters must carry the colon: "K" alone yields a relative
            // path and the data silently lands next to the executable.
            let drive = if request.target_drive.ends_with(':') {
                request.target_drive.clone()
            } else {
                format!("{}:", request.target_drive)
            };
            let target = match request.target_path.as_deref().map(str::trim) {
                Some(p) if !p.is_empty() => PathBuf::from(p),
                _ => {
                    let name = source
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "target".to_string());
                    PathBuf::from(format!("{}\\{}", drive, name))
                }
            };
            let protected = app.settings.read().protected_paths.clone();
            let conn = app.db.lock();
            crate::services::migrate::start(
                &conn,
                &app.emitter,
                source,
                target,
                drive,
                request.tool,
                request.method,
                request.verify_level,
                request.source_handling,
                &protected,
                &tid,
            )
        })
        .await;
        match r {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => tracing::error!("migration task failed: {e}"),
            Err(e) => tracing::error!("migration task crashed: {e}"),
        }
    });
    Ok(task_id)
}


#[tauri::command]
pub async fn migrate_cancel(state: State<'_, Arc<AppState>>, task_id: String) -> AppResult<()> {
    let conn = state.db.lock();
    crate::services::migrate::cancel(&conn, &task_id)
}

#[tauri::command]
pub async fn migrate_retry(state: State<'_, Arc<AppState>>, task_id: String) -> AppResult<()> {
    let conn = state.db.lock();
    crate::services::migrate::retry(&conn, &state.emitter, &task_id)
}

#[tauri::command]
pub async fn migrate_resume(state: State<'_, Arc<AppState>>, task_id: String) -> AppResult<()> {
    let conn = state.db.lock();
    crate::services::migrate::resume(&conn, &task_id)
}

// ───────────────────────── task ─────────────────────────

#[tauri::command]
pub async fn task_list(
    state: State<'_, Arc<AppState>>,
    filter: TaskFilter,
) -> AppResult<Vec<MigrationTask>> {
    let conn = state.db.lock();
    crate::services::task::list(
        &conn,
        filter.status,
        filter.tool,
        filter.limit.unwrap_or(50),
    )
}

#[tauri::command]
pub async fn task_detail(state: State<'_, Arc<AppState>>, task_id: String) -> AppResult<MigrationTask> {
    let conn = state.db.lock();
    crate::services::task::detail(&conn, &task_id)
}

#[tauri::command]
pub async fn task_log(state: State<'_, Arc<AppState>>, task_id: String) -> AppResult<Vec<TaskLogEntry>> {
    let conn = state.db.lock();
    let entries = crate::services::task::log(&conn, &task_id)?;
    Ok(entries
        .into_iter()
        .map(|e| TaskLogEntry {
            ts: e.ts,
            phase: e.phase,
            level: e.level,
            message: e.message,
        })
        .collect())
}

#[tauri::command]
pub async fn task_export_log(
    state: State<'_, Arc<AppState>>,
    task_id: String,
    dest: String,
) -> AppResult<String> {
    let conn = state.db.lock();
    crate::services::task::export_log(&conn, &task_id, &dest)
}

// ───────────────────────── rollback ─────────────────────────

#[tauri::command]
pub async fn rollback_list_snapshots(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<RollbackSnapshot>> {
    let conn = state.db.lock();
    crate::services::rollback::list_snapshots(&conn)
}

#[tauri::command]
pub async fn rollback_execute(
    state: State<'_, Arc<AppState>>,
    snapshot_id: String,
) -> AppResult<()> {
    let conn = state.db.lock();
    crate::services::rollback::execute(&conn, &snapshot_id)
}

#[tauri::command]
pub async fn rollback_verify_snapshot(
    state: State<'_, Arc<AppState>>,
    snapshot_id: String,
) -> AppResult<SnapshotStatus> {
    let conn = state.db.lock();
    crate::services::rollback::verify_snapshot(&conn, &snapshot_id)
}

#[tauri::command]
pub async fn rollback_cleanup(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    let retain = state.settings.read().snapshot_retention as usize;
    let conn = state.db.lock();
    crate::services::rollback::cleanup(&conn, retain)?;
    Ok(())
}


// ───────────────────────── settings ─────────────────────────

#[tauri::command]
pub async fn settings_get(state: State<'_, Arc<AppState>>) -> AppResult<DiskStrategy> {
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn settings_update(
    state: State<'_, Arc<AppState>>,
    strategy: DiskStrategy,
) -> AppResult<()> {
    // Spec: snapshot support must stay on while un-rolled-back migrations exist.
    if !strategy.snapshot_enabled {
        let active = {
            let conn = state.db.lock();
            crate::services::rollback::list_snapshots(&conn)?
                .into_iter()
                .any(|s| s.status == SnapshotStatus::Active)
        };
        if active {
            return Err(AppError::CheckFailed(
                "存在未回滚的迁移，禁止关闭快照功能".into(),
            ));
        }
    }
    {
        let mut guard = state.settings.write();
        *guard = strategy.clone();
    }
    crate::infra::store::json::save(&strategy).await
}

#[tauri::command]
pub async fn settings_protected_paths_add(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<Vec<String>> {
    let strategy = {
        let mut guard = state.settings.write();
        if !guard.protected_paths.contains(&path) {
            guard.protected_paths.push(path);
        }
        guard.clone()
    };
    crate::infra::store::json::save(&strategy).await?;
    Ok(strategy.protected_paths)
}

#[tauri::command]
pub async fn settings_protected_paths_remove(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<Vec<String>> {
    let strategy = {
        let mut guard = state.settings.write();
        guard.protected_paths.retain(|p| p != &path);
        guard.clone()
    };
    crate::infra::store::json::save(&strategy).await?;
    Ok(strategy.protected_paths)
}

#[tauri::command]
pub async fn settings_protected_paths_list(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<String>> {
    Ok(state.settings.read().protected_paths.clone())
}

// ───────────────────────── env ─────────────────────────

#[tauri::command]
pub async fn env_list(state: State<'_, Arc<AppState>>) -> AppResult<Vec<DevEnvironment>> {
    let conn = state.db.lock();
    Ok(crate::services::scan::get_cached(&conn)?.unwrap_or_default())
}

#[tauri::command]
pub async fn env_detail(state: State<'_, Arc<AppState>>, tool: ToolType) -> AppResult<DevEnvironment> {
    let conn = state.db.lock();
    let envs = crate::services::scan::get_cached(&conn)?.unwrap_or_default();
    envs.into_iter()
        .find(|e| e.tool == tool)
        .ok_or_else(|| AppError::CheckFailed(format!("未找到工具环境: {:?}", tool)))
}

#[tauri::command]
pub async fn env_health_check(tool: ToolType) -> AppResult<HealthState> {
    // Prefer the tool spec's verify shell (server-tunable); fall back to a
    // plain `--version` probe when no spec is available.
    let ok = match crate::domain::scanner::specs::verify_command(tool) {
        Some(shell) => crate::infra::winapi::quiet::command("cmd")
            .args(["/C", &shell])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false),
        None => {
            let exe = crate::domain::scanner::tool_table::capability_for(tool)
                .and_then(|c| c.executable);
            match exe {
                Some(exe) => crate::infra::winapi::quiet::command(&exe)
                    .arg("--version")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false),
                None => false,
            }
        }
    };
    Ok(if ok {
        HealthState::Healthy
    } else {
        HealthState::Unhealthy
    })
}

#[tauri::command]
pub async fn env_migrate(
    state: State<'_, Arc<AppState>>,
    request: MigrateRequest,
) -> AppResult<String> {
    migrate_start(state, request).await
}

#[tauri::command]
pub async fn env_restore(
    state: State<'_, Arc<AppState>>,
    directory_id: String,
) -> AppResult<()> {
    // directory_id is "<prefix>-<Tool>-<path>"; splitn(3) keeps the full path
    // (which may itself contain '-') in the third segment.
    let path = directory_id
        .splitn(3, '-')
        .nth(2)
        .ok_or_else(|| AppError::CheckFailed(format!("目录 id 无法解析: {}", directory_id)))?;
    let conn = state.db.lock();
    let snap = crate::services::rollback::list_snapshots(&conn)?
        .into_iter()
        .find(|s| s.source_path == path && s.status == SnapshotStatus::Active)
        .ok_or_else(|| AppError::CheckFailed(format!("未找到可恢复的快照: {}", path)))?;
    crate::services::rollback::execute(&conn, &snap.id)
}

/// Run the configured cleanup policy for a tool (shell command or stale-file
/// pruning). Returns a human-readable summary for the UI toast.
#[tauri::command]
pub async fn env_cleanup(
    state: State<'_, Arc<AppState>>,
    tool: ToolType,
) -> AppResult<String> {
    let report = crate::domain::scanner::specs::cleanup_tool(tool)?;
    let tool_name = format!("{:?}", tool);
    let summary = if report.removed_files > 0 {
        format!(
            "{}：删除 {} 个过期文件，释放 {}",
            report.mode,
            report.removed_files,
            {
                use std::fmt::Write as _;
                let mut s = String::new();
                let mut bytes = report.removed_bytes;
                for unit in ["B", "KB", "MB", "GB"] {
                    if bytes < 1024 {
                        let _ = write!(s, "{} {}", bytes, unit);
                        break;
                    }
                    bytes /= 1024;
                }
                s
            }
        )
    } else if !report.output.is_empty() {
        format!("{}：{}", report.mode, report.output)
    } else {
        format!("{}：无过期文件需要清理", report.mode)
    };
    {
        let conn = state.db.lock();
        crate::domain::audit::logger::log_info(
            &conn,
            "cleanup",
            &tool_name,
            &summary,
            None,
        )?;
    }
    Ok(summary)
}

/// Wipe every file under a scanned cache directory (root kept). High-risk:
/// guarded by absolute-path check, UI double-confirm and audit logging.
#[tauri::command]
pub async fn dir_clear(state: State<'_, Arc<AppState>>, path: String) -> AppResult<String> {
    let dir = PathBuf::from(&path);
    if !dir.is_absolute() {
        return Err(AppError::CheckFailed(format!("路径必须是绝对路径: {}", path)));
    }
    let (files, bytes) = crate::domain::cleanup::clear_dir_contents(&dir);
    let mut size = bytes;
    let mut human = String::new();
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1024 {
            human = format!("{} {}", size, unit);
            break;
        }
        size /= 1024;
    }
    let summary = format!("删除 {} 个文件，释放 {}", files, human);
    {
        let conn = state.db.lock();
        crate::domain::audit::logger::log_info(&conn, "dir_clear", &path, &summary, None)?;
    }
    Ok(summary)
}

// ───────────────────────── dashboard ─────────────────────────

#[tauri::command]
pub async fn dashboard_overview(state: State<'_, Arc<AppState>>) -> AppResult<DashboardOverview> {
    let disks = crate::infra::winapi::disk::list_disks()?;
    let (threshold, timeout) = {
        let s = state.settings.read();
        (s.alert_threshold_percent, s.scan_timeout_seconds as u64)
    };
    let conn = state.db.lock();
    crate::services::dashboard::overview(&conn, &disks, threshold, timeout)
}

// ───────────────────────── onboarding ─────────────────────────

#[tauri::command]
pub async fn onboarding_check(state: State<'_, Arc<AppState>>) -> AppResult<bool> {
    let conn = state.db.lock();
    crate::services::onboarding::check(&conn)
}

#[tauri::command]
pub async fn onboarding_complete(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    let conn = state.db.lock();
    crate::services::onboarding::complete(&conn)
}

#[tauri::command]
pub async fn onboarding_suggestions(
    state: State<'_, Arc<AppState>>,
) -> AppResult<Vec<MigrationSuggestion>> {
    let drive = {
        let s = state.settings.read();
        s.default_target_drive.clone()
    };
    let drive = match drive {
        Some(d) => d,
        None => crate::infra::winapi::disk::list_disks()?
            .into_iter()
            .filter(|d| !d.is_system && !d.unavailable)
            .max_by_key(|d| d.free_bytes)
            .map(|d| d.drive_letter)
            .unwrap_or_else(|| "C:".to_string()),
    };
    let conn = state.db.lock();
    crate::services::onboarding::suggestions(&conn, &drive)
}

// ───────────────────────── tool specs ─────────────────────────

/// Current tool spec document (built-in or user/server override).
#[tauri::command]
pub async fn tool_specs_get() -> AppResult<crate::domain::scanner::specs::ToolSpecs> {
    Ok(crate::domain::scanner::specs::load())
}

/// Import (and persist) a spec document — e.g. fetched from a server. The
/// frontend downloads the JSON and hands it over, keeping the backend free of
/// an HTTP client dependency.
#[tauri::command]
pub async fn tool_specs_import(json: String) -> AppResult<()> {
    let specs: crate::domain::scanner::specs::ToolSpecs = serde_json::from_str(&json)
        .map_err(|e| AppError::CheckFailed(format!("无效的组件配置 JSON: {}", e)))?;
    crate::domain::scanner::specs::validate(&specs)?;
    crate::domain::scanner::specs::save(&specs)
}

// ───────────────────────── request/report DTOs ─────────────────────────

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct MigrateRequest {
    pub source_path: String,
    pub target_drive: String,
    /// Optional explicit target directory; defaults to `<drive>\<source name>`.
    #[serde(default)]
    pub target_path: Option<String>,
    pub tool: ToolType,
    pub method: MigrationMethod,
    pub verify_level: VerifyLevel,
    pub source_handling: SourceHandling,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct PrecheckReport {
    pub passed: bool,
    pub items: Vec<PrecheckItem>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct PrecheckItem {
    pub key: String,
    pub passed: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct OccupyingProcessInfo {
    pub pid: u32,
    pub name: String,
    pub executable: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct TaskFilter {
    pub status: Option<TaskStatus>,
    pub tool: Option<ToolType>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../src/types/")]
pub struct TaskLogEntry {
    pub ts: i64,
    pub phase: String,
    pub level: String,
    pub message: String,
}
