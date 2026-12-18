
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
///
/// T2-05: signature kept (NFR-06), execution now flows through the unified
/// batch executor with legacy options (no incomplete-stats gate, explicit
/// confirm=true) so the AK-history / one-click import entry points behave
/// exactly as before while inheriting the truthful counting semantics.
#[tauri::command]
pub async fn env_cleanup(state: State<'_, Arc<AppState>>, tool: ToolType) -> AppResult<String> {
    let protected = state.settings.read().protected_paths.clone();
    let conn = state.db.lock();
    let reports = crate::domain::cleanup::execute::execute_batch(
        &conn,
        &protected,
        &[crate::domain::models::CleanupRequest { tool, path: None, confirm: true }],
        crate::domain::cleanup::execute::ExecuteOptions::legacy(),
    )?;
    // State sync: a successful cleanup changed the disk — the cached size is
    // stale by definition. Drop the row; the UI's rescan_tool rebuilds it
    // with the real post-cleanup numbers.
    for item in &reports {
        if item.status == crate::domain::models::CleanupItemStatus::Success && !item.path.is_empty() {
            let _ = conn.execute(
                "DELETE FROM scan_cache WHERE path = ?1 COLLATE NOCASE",
                [&item.path],
            );
        }
    }
    Ok(crate::domain::cleanup::execute::first_item_summary(&reports))
}

/// Single/batch cleanup execution (R2-03, T2-05). Items run serially; each
/// one passes the full guard chain, is risk-gated and independently audited.
/// Failures/skips never abort the rest of the batch. An empty list is a
/// parameter error.
#[tauri::command]
pub async fn cleanup_execute(
    state: State<'_, Arc<AppState>>,
    requests: Vec<crate::domain::models::CleanupRequest>,
) -> AppResult<Vec<crate::domain::models::CleanupItemReport>> {
    let protected = state.settings.read().protected_paths.clone();
    let conn = state.db.lock();
    let reports = crate::domain::cleanup::execute::execute_batch(
        &conn,
        &protected,
        &requests,
        crate::domain::cleanup::execute::ExecuteOptions::batch(),
    )?;
    // State sync: successful items changed the disk — drop their cached rows
    // so no page can serve the pre-cleanup size (the UI rescan rebuilds them
    // with the real post-cleanup numbers).
    for item in &reports {
        if item.status == crate::domain::models::CleanupItemStatus::Success && !item.path.is_empty() {
            let _ = conn.execute(
                "DELETE FROM scan_cache WHERE path = ?1 COLLATE NOCASE",
                [&item.path],
            );
        }
    }
    Ok(reports)
}

/// Wipe every file under a scanned cache directory (root kept). High-risk:
/// the FULL safety chain runs in the backend (normalize → ownership →
/// protected paths → DirType permission); the UI button is display guidance
/// only (R1-01..R1-07, NFR-03). Deletions run outside any DB lock.
///
/// State-sync contract (R-状态同步):
/// - path missing → `Empty` (already cleared, never a repeat-delete error)
/// - junction/symlink root → the LINK is removed, contents untouched
///   (`LinkOnly`) — walkdir always follows the root, so recursing would
///   wipe the REAL migration target behind a DeleteAndLink migration
/// - the result is disk-verified (`remaining_*`) and the scan_cache row is
///   synced to the true post-delete size before this command returns
/// - a migration target (scan_cache.migrated_to) under the path hard-blocks
///   the deletion — user data on the target disk can never be swallowed
#[tauri::command]
pub async fn dir_clear(
    state: State<'_, Arc<AppState>>,
    path: String,
    confirm: Option<bool>,
) -> AppResult<DirClearResult> {
    use crate::domain::models::ClearStatus;

    // Snapshot the protected list without holding the settings lock during
    // the (potentially long) deletion.
    let protected = state.settings.read().protected_paths.clone();

    // Guard chain: pure computation, no filesystem writes.
    let decision = match crate::domain::cleanup::guard::check_dir_clear(&path, confirm, &protected) {
        Ok(d) => d,
        Err(err) => {
            // Audit the refusal too (R1-07). A failed audit write must not
            // mask the rejection (NFR-08 guard).
            {
                let conn = state.db.lock();
                let details = serde_json::json!({ "confirm": confirm, "rejected": err.message() });
                if let Err(e) = crate::domain::audit::logger::log_info_details(
                    &conn, "dir_clear", &path, "rejected", &details,
                ) {
                    tracing::warn!("dir_clear audit write failed: {e}");
                }
            }
            return Err(err);
        }
    };

    let normalized = decision.normalized_path.clone();
    let dir = std::path::PathBuf::from(&normalized);

    // A migration target under the deleted path can never be swallowed
    // (AC9): scan_cache.migrated_to holds every live target path.
    {
        let mut conn = state.db.lock();
        let targets: Vec<String> = {
            let mut stmt =
                conn.prepare("SELECT migrated_to FROM scan_cache WHERE migrated_to IS NOT NULL")?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .filter_map(|e| e.ok())
                .collect();
            rows
        };
        for t in targets {
            if t == normalized || t.starts_with(&format!("{}\\", normalized)) {
                let msg = format!("该目录包含迁移目标，禁止清空（目标: {t}）");
                if let Err(e) = crate::domain::audit::logger::log_info_details(
                    &state.db.lock(),
                    "dir_clear",
                    &normalized,
                    "rejected",
                    &serde_json::json!({ "reason": msg }),
                ) {
                    tracing::warn!("dir_clear audit write failed: {e}");
                }
                return Err(crate::error::AppError::SafetyRejected(msg));
            }
        }
    }

    // Link root (junction/symlink from a DeleteAndLink migration): remove the
    // link itself, NEVER its contents. The tool recreates a plain directory
    // on next write; the real target data stays intact.
    if crate::infra::fs::size::is_symlink_root(&dir) {
        let link_removed = crate::domain::cleanup::remove_link_root(&dir)?;
        let result = DirClearResult {
            path: normalized.clone(),
            tool: decision.tool,
            dir_type: decision.dir_type,
            removed_files: 0,
            removed_bytes: 0,
            failed_files: if link_removed { 0 } else { 1 },
            status: if link_removed { ClearStatus::LinkOnly } else { ClearStatus::Partial },
            remaining_files: 0,
            remaining_bytes: 0,
        };
        {
            let conn = state.db.lock();
            let _ = conn.execute(
                "UPDATE scan_cache SET size_bytes = 0, scan_status = 'Completed' WHERE path = ?1",
                [&normalized],
            );
            let details = serde_json::json!({ "status": "link_only", "link_removed": link_removed });
            if let Err(e) = crate::domain::audit::logger::log_info_details(
                &conn, "dir_clear", &normalized, "ok", &details,
            ) {
                tracing::warn!("dir_clear audit write failed: {e}");
            }
        }
        return Ok(result);
    }

    // Path missing → treated as already cleared (no repeat-delete error).
    if !dir.is_dir() {
        let result = DirClearResult {
            path: normalized.clone(),
            tool: decision.tool,
            dir_type: decision.dir_type,
            removed_files: 0,
            removed_bytes: 0,
            failed_files: 0,
            status: ClearStatus::Empty,
            remaining_files: 0,
            remaining_bytes: 0,
        };
        {
            let conn = state.db.lock();
            let _ = conn.execute(
                "UPDATE scan_cache SET size_bytes = 0, scan_status = 'Completed' WHERE path = ?1",
                [&normalized],
            );
            if let Err(e) = crate::domain::audit::logger::log_info_details(
                &conn, "dir_clear", &normalized, "ok", &serde_json::json!({ "status": "empty" }),
            ) {
                tracing::warn!("dir_clear audit write failed: {e}");
            }
        }
        return Ok(result);
    }

    // Deletion happens OUTSIDE any DB lock so a long clear never blocks
    // dashboard/scan commands (design constraint).
    let outcome = crate::domain::cleanup::clear_dir_contents(&dir);

    // Disk-verified residue: what ACTUALLY remains after the deletion, right
    // now, from the filesystem — never the pre-delete numbers.
    let residue = crate::infra::fs::size::dir_stats_sync(&dir, 2);
    let status = if outcome.failed_files > 0 { ClearStatus::Partial } else { ClearStatus::Completed };

    let result = DirClearResult {
        path: normalized.clone(),
        tool: decision.tool,
        dir_type: decision.dir_type,
        removed_files: outcome.removed_files,
        removed_bytes: outcome.removed_bytes,
        failed_files: outcome.failed_files,
        status,
        remaining_files: residue.file_count,
        remaining_bytes: residue.size_bytes,
    };

    // Sync the cache row to the verified post-delete state so every page
    // (dashboard / reload / environments) sees the truth even before the
    // frontend triggers the per-tool rescan.
    {
        let conn = state.db.lock();
        let _ = conn.execute(
            "UPDATE scan_cache SET size_bytes = ?1, scan_status = ?2 WHERE path = ?3",
            rusqlite::params![
                result.remaining_bytes as i64,
                format!("{:?}", residue.status),
                normalized
            ],
        );
    }

    // Audit success (R1-07): structured details for retrieval.
    {
        let conn = state.db.lock();
        let details = serde_json::json!({
            "tool": format!("{:?}", result.tool),
            "dir_type": format!("{:?}", result.dir_type),
            "confirm": confirm,
            "removed_files": result.removed_files,
            "removed_bytes": result.removed_bytes,
            "failed_files": result.failed_files,
            "status": format!("{:?}", result.status),
            "remaining_files": result.remaining_files,
            "remaining_bytes": result.remaining_bytes,
        });
        if let Err(e) = crate::domain::audit::logger::log_info_details(
            &conn, "dir_clear", &result.path, "ok", &details,
        ) {
            tracing::warn!("dir_clear audit write failed: {e}");
        }
    }
    Ok(result)
}

/// Re-scan ONE component from disk and refresh its cache rows. The fast
/// state-refresh path after a delete/migrate/cleanup: per-tool cost instead
/// of a full scan, migrated_to preserved by `update_tool_cache`.
#[tauri::command]
pub async fn rescan_tool(state: State<'_, Arc<AppState>>, tool: ToolType) -> AppResult<DevEnvironment> {
    let timeout = state.settings.read().scan_timeout_seconds as u64;
    let env = crate::domain::scanner::default_scan::scan_tool(tool, timeout).await?;
    {
        let conn = state.db.lock();
        crate::services::scan::update_tool_cache(&conn, &env)?;
    }
    Ok(env)
}

/// Resolution details for every directory entry of a tool (R3-12): feeds the
/// 「已探测/推断」 labels on the scan page and AC3-4/3-5/3-6 verification.
#[tauri::command]
pub async fn resolve_tool_paths(
    tool: ToolType,
) -> AppResult<Vec<crate::domain::models::ResolvedDirInfo>> {
    let os = crate::domain::scanner::specs::current_os();
    let name = format!("{:?}", tool);
    let mut out = Vec::new();
    for spec in crate::domain::scanner::specs::load().tools {
        if spec.tool != name || spec.os != os {
            continue;
        }
        for dir in &spec.dirs {
            let input = crate::domain::scanner::resolver::TieredInput::from(dir);
            let r = crate::domain::scanner::resolver::resolve_input(input);
            out.push(crate::domain::models::ResolvedDirInfo {
                dir_type: parse_dir_type(&dir.dir_type),
                path: r.path.to_string_lossy().to_string(),
                source: r.source,
                exists: r.exists,
                probe_id: r.probe_id,
            });
        }
    }
    Ok(out)
}

fn parse_dir_type(s: &str) -> crate::domain::models::DirType {
    serde_json::from_str(&format!("\"{}\"", s)).unwrap_or(crate::domain::models::DirType::Cache)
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

// ───────────────────────── cleanup (batch 2) ─────────────────────────

/// Read-only cleanup preview (R2-01): reports what WOULD be cleaned (file
/// count, estimated bytes, risk level) without touching the directory.
/// Data-level and missing dirs yield `allowed=false` + reason, not errors.
#[tauri::command]
pub async fn cleanup_preview(
    state: State<'_, Arc<AppState>>,
    tool: ToolType,
    path: Option<String>,
) -> AppResult<CleanupPreview> {
    let (protected, timeout) = {
        let s = state.settings.read();
        (s.protected_paths.clone(), s.scan_timeout_seconds as u64)
    };
    Ok(crate::domain::cleanup::preview::preview(tool, path, &protected, timeout))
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
