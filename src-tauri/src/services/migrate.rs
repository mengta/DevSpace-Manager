use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use rusqlite::Connection;
use uuid::Uuid;

use crate::api::events::EventEmitter;
use crate::domain::migrator::{precheck as precheck_domain, strategy};
use crate::domain::models::{
    DiskInfo, ManagedDirectory, MigrateState, MigrationMethod, MigrationTask, SourceHandling,
    TaskProgress, TaskStatus, ToolType, VerifyLevel,
};
use crate::error::{AppError, AppResult};

/// Pre-migration checklist (pure read).
pub fn precheck(
    source: &std::path::Path,
    target_disk: &DiskInfo,
    method: MigrationMethod,
    tool: ToolType,
    required_bytes: u64,
    protected_paths: &[String],
    can_symlink: bool,
    is_admin: bool,
) -> AppResult<precheck_domain::CheckReport> {
    precheck_domain::run(
        source,
        target_disk,
        method,
        tool,
        required_bytes,
        protected_paths,
        can_symlink,
        is_admin,
    )
}

/// Detect processes holding the source directory.
pub fn detect_occupancy(source: &std::path::Path) -> AppResult<Vec<crate::domain::process::detector::OccupyingProcess>> {
    crate::domain::process::detector::list_holders(source)
}

/// Kill processes by PID.
pub fn kill_processes(pids: Vec<u32>) -> AppResult<()> {
    for pid in pids {
        crate::domain::process::detector::kill(pid)?;
    }
    Ok(())
}

/// Hard guard: relative paths would silently relocate data next to the
/// executable (e.g. "K\Docker" instead of "K:\Docker"). Pure function so the
/// rejection contract is unit-testable.
fn ensure_absolute_paths(
    source: &std::path::Path,
    target: &std::path::Path,
) -> AppResult<()> {
    if !source.is_absolute() || !target.is_absolute() {
        return Err(AppError::CheckFailed(format!(
            "源/目标必须是绝对路径: source={}, target={}",
            source.display(),
            target.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod path_guard_tests {
    use super::*;

    #[test]
    fn rejects_relative_source() {
        let err = ensure_absolute_paths(
            std::path::Path::new(r"K\Docker"),
            std::path::Path::new(r"K:\Docker"),
        );
        assert!(err.is_err(), "relative source must be rejected");
    }

    #[test]
    fn rejects_relative_target() {
        let err = ensure_absolute_paths(
            std::path::Path::new(r"C:\cache"),
            std::path::Path::new(r"K\Docker"),
        );
        assert!(err.is_err(), "relative target must be rejected");
    }

    #[test]
    fn accepts_absolute_pair() {
        let (source, target) = if cfg!(windows) {
            (r"C:\cache", r"K:\Docker")
        } else {
            ("/tmp/cache", "/tmp/docker")
        };
        assert!(ensure_absolute_paths(
            std::path::Path::new(source),
            std::path::Path::new(target),
        )
        .is_ok());
    }
}

/// Execute the migration Saga: snapshot → precheck → migrate → verify → source
/// handling → audit. On any failure, automatically roll back.
///
/// Returns the final task status.
pub fn start(
    conn: &Connection,
    emitter: &EventEmitter,
    source: PathBuf,
    target: PathBuf,
    target_drive: String,
    tool: ToolType,
    method: MigrationMethod,
    verify_level: VerifyLevel,
    source_handling: SourceHandling,
    _protected_paths: &[String],
    task_id: &str,
) -> AppResult<String> {
    ensure_absolute_paths(&source, &target)?;
    let task_id = task_id.to_string();
    let snapshot_id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().timestamp();

    // 1. Single walk of the source tree, reused by snapshot/copy/progress
    //    (three separate traversals were a real bottleneck on large trees).
    let entries = crate::infra::fs::walk::walk(&source, &[])?;
    let (file_count, total_bytes) = entries
        .iter()
        .fold((0u64, 0u64), |(c, s), e| {
            if e.is_dir { (c, s) } else { (c + 1, s + e.size) }
        });
    let mut task = MigrationTask {
        id: task_id.clone(),
        source_path: source.to_string_lossy().to_string(),
        target_path: target.to_string_lossy().to_string(),
        target_drive: target_drive.clone(),
        tool,
        method,
        verify_level,
        source_handling,
        status: TaskStatus::Running,
        state: MigrateState::Snapshotting,
        total_bytes,
        processed_bytes: 0,
        file_count,
        processed_files: 0,
        speed_bps: 0,
        started_at: Some(now),
        finished_at: None,
        snapshot_id: Some(snapshot_id.clone()),
        error_message: None,
    };
    persist_task(conn, &task)?;
    emit_progress(emitter, &task);

    // 2. Snapshot.
    let snapshot = match crate::domain::snapshot::manager::generate(
        &snapshot_id,
        &task_id,
        tool,
        &source,
        method,
        entries.clone(),
        &[],
    ) {
        Ok(s) => s,
        Err(e) => return fail_with_rollback(conn, emitter, &mut task, e),
    };

    // Persist the snapshot record so rollback listing/execution can find it
    // (the manager only writes manifest files to disk).
    persist_snapshot(conn, &snapshot)?;

    // 3. Execute migration strategy.
    task.state = MigrateState::Copying;
    persist_task(conn, &task)?;
    emit_progress(emitter, &task);

    let cancel = Arc::new(AtomicBool::new(false));
    let processed = Arc::new(AtomicU64::new(0));
    let total = Arc::new(AtomicU64::new(total_bytes));
    let emitter_clone = emitter.clone();
    let processed_c = processed.clone();
    let total_c = total.clone();
    let task_id_c = task_id.clone();
    let progress: Arc<dyn Fn(u64, u64, u64, u64) + Send + Sync> = Arc::new(move |p, t, pf, fc| {
        processed_c.store(p, Ordering::Relaxed);
        total_c.store(t, Ordering::Relaxed);
        emitter_clone.task_progress(&TaskProgress {
            task_id: task_id_c.clone(),
            state: MigrateState::Copying,
            processed_bytes: p,
            total_bytes: t,
            processed_files: pf,
            file_count: fc,
            speed_bps: 0,
        }).ok();
    });

    let ctx = strategy::MigrationContext {
        source: source.clone(),
        target: target.clone(),
        tool,
        method,
        entries,
        cancel: cancel.clone(),
        progress,
        processed_bytes: processed.clone(),
        total_bytes: total.clone(),
    };
    let strat = strategy::select(method);
    if let Err(e) = strat.execute(&ctx) {
        return fail_with_rollback(conn, emitter, &mut task, e);
    }
    task.processed_bytes = total_bytes;
    task.processed_files = file_count;
    persist_task(conn, &task)?;
    emit_progress(emitter, &task);

    // 4. Verify.
    task.state = MigrateState::Verifying;
    persist_task(conn, &task)?;
    emit_progress(emitter, &task);
    let verifier = crate::domain::verifier::strategy::select(verify_level);
    let report = match verifier.verify(&source, &target) {
        Ok(r) => r,
        Err(e) => return fail_with_rollback(conn, emitter, &mut task, e),
    };
    if !report.passed {
        return fail_with_rollback(
            conn,
            emitter,
            &mut task,
            AppError::VerifyFailed(format!("{} 个文件不一致", report.mismatches.len())),
        );
    }

    // 5. Source handling.
    task.state = MigrateState::SourceHandling;
    persist_task(conn, &task)?;
    if let Err(e) = handle_source(&source, &target, source_handling, method) {
        return fail_with_rollback(conn, emitter, &mut task, e);
    }

    // 6. Tool sanity check with output expectation (e.g. verify that maven's
    //    repository address now points at the migration target). Non-fatal:
    //    the data is already verified, this only surfaces config drift.
    let mut verify_message: Option<String> = None;
    if let Some(cmd) = crate::domain::scanner::specs::verify_command(tool) {
        let outcome = match crate::domain::scanner::specs::run_shell_capture(&cmd) {
            Some((ok, stdout)) => {
                let expect =
                    crate::domain::scanner::specs::verify_expectation(tool, &target.to_string_lossy());
                match &expect {
                    Some(exp) if ok && !stdout.contains(exp.as_str()) => Some(format!(
                        "期望输出包含 [{}]，实际输出: {}",
                        exp,
                        truncate_for_log(&stdout, 200)
                    )),
                    Some(_) if !ok => Some("命令执行失败（可能需重启终端使配置生效）".into()),
                    _ => None,
                }
            }
            None => Some("验证命令无法启动".into()),
        };
        match outcome {
            Some(reason) => {
                crate::domain::audit::logger::log_info(
                    conn,
                    "migrate_verify_warning",
                    &source.to_string_lossy(),
                    &format!("迁移后工具验证未通过: {} → {}", cmd, reason),
                    Some(&task_id),
                )?;
                verify_message = Some(format!("迁移完成，但工具验证未通过：{}", reason));
            }
            None => {
                crate::domain::audit::logger::log_info(
                    conn,
                    "migrate_verify",
                    &source.to_string_lossy(),
                    &format!("迁移后工具验证通过: {}", cmd),
                    Some(&task_id),
                )?;
                verify_message = Some(format!("迁移完成，工具验证通过（{}）", cmd));
            }
        }
    }

    // 7. Audit + complete.
    task.state = MigrateState::Completed;
    task.status = TaskStatus::Completed;
    task.finished_at = Some(chrono::Utc::now().timestamp());
    persist_task(conn, &task)?;
    // Refresh the scan cache so the Scan page reflects the migrated state
    // when the user goes back.
    let _ = conn.execute(
        "UPDATE scan_cache SET migrated_to = ?1 WHERE path = ?2",
        rusqlite::params![task.target_path, task.source_path],
    );
    emit_progress(emitter, &task);
    crate::domain::audit::logger::log_info(
        conn,
        "migrate",
        &source.to_string_lossy(),
        "completed",
        Some(&task_id),
    )?;
    let _ = snapshot; // snapshot retained for later rollback
    emitter
        .task_completed(&task_id, "Completed", verify_message.as_deref())
        .ok();
    Ok(task_id)
}

fn handle_source(
    source: &std::path::Path,
    target: &std::path::Path,
    handling: SourceHandling,
    method: MigrationMethod,
) -> AppResult<()> {
    match handling {
        SourceHandling::Keep => Ok(()),
        SourceHandling::DeleteAfterConfirm => {
            // The caller (UI) confirmed; delete the source.
            if source.exists() {
                std::fs::remove_dir_all(source)?;
            }
            Ok(())
        }
        SourceHandling::DeleteAndLink => {
            if source.exists() {
                std::fs::remove_dir_all(source)?;
            }
            match method {
                MigrationMethod::Junction => {
                    #[cfg(windows)]
                    {
                        std::fs::create_dir_all(source)?;
                        crate::infra::winapi::junction::create_junction(source, target)
                    }
                    #[cfg(not(windows))]
                    {
                        Err(AppError::FsUnsupported(
                            "Junction 仅支持 Windows/NTFS".into(),
                        ))
                    }
                }
                MigrationMethod::Symlink => {
                    crate::infra::winapi::symlink::create_symlink(source, target, true)
                }
                _ => Ok(()),
            }
        }
    }
}

fn fail_with_rollback(
    conn: &Connection,
    emitter: &EventEmitter,
    task: &mut MigrationTask,
    err: AppError,
) -> AppResult<String> {
    task.error_message = Some(err.to_string());
    task.state = MigrateState::RollingBack;
    task.status = TaskStatus::Failed;
    persist_task(conn, task)?;
    emit_progress(emitter, task);

    // Attempt rollback: remove redirect / restore backed-up configs.
    if let Some(sid) = &task.snapshot_id {
        if let Ok(Some(snap)) = load_snapshot(conn, sid) {
            let _ = crate::domain::snapshot::manager::restore(&snap);
        }
    }
    // Data compensation: the junction/symlink strategy deletes the source before
    // redirecting; if we failed after the copy, bring the data back so the
    // original tool keeps working.
    compensate_data(&task);
    task.state = MigrateState::RolledBack;
    task.status = TaskStatus::RolledBack;
    task.finished_at = Some(chrono::Utc::now().timestamp());
    persist_task(conn, task)?;
    emit_progress(emitter, task);
    crate::domain::audit::logger::log_error(
        conn,
        "migrate",
        &task.source_path,
        &format!("rolled back: {}", err),
        Some(&task.id),
    )?;
    emitter
        .task_completed(
            &task.id,
            "RolledBack",
            Some(&format!("迁移失败，已自动回滚：{}", err)),
        )
        .ok();
    Ok(task.id.clone())
}

/// Cancel a running task by setting its cancel flag. The actual flag is held in
/// the task runner; here we mark the DB row.
pub fn cancel(conn: &Connection, task_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE migration_tasks SET status = 'Cancelled', finished_at = ?1 WHERE id = ?2",
        rusqlite::params![chrono::Utc::now().timestamp(), task_id],
    )?;
    Ok(())
}

/// Retry a failed task from scratch (reuses the snapshot).
pub fn retry(conn: &Connection, _emitter: &EventEmitter, task_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE migration_tasks SET status = 'Pending', state = 'Idle', processed_bytes = 0, processed_files = 0, error_message = NULL WHERE id = ?1",
        rusqlite::params![task_id],
    )?;
    Ok(())
}

/// Resume an interrupted task (skip already-copied files).
pub fn resume(conn: &Connection, task_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE migration_tasks SET status = 'Running', state = 'Copying' WHERE id = ?1 AND status = 'Interrupted'",
        rusqlite::params![task_id],
    )?;
    Ok(())
}

fn persist_task(conn: &Connection, task: &MigrationTask) -> AppResult<()> {
    conn.execute(
        "INSERT OR REPLACE INTO migration_tasks
         (id, source_path, target_path, target_drive, tool, method, verify_level, source_handling,
          status, state, total_bytes, processed_bytes, file_count, processed_files, speed_bps,
          started_at, finished_at, snapshot_id, error_message, created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
        rusqlite::params![
            task.id, task.source_path, task.target_path, task.target_drive,
            format!("{:?}", task.tool), format!("{:?}", task.method),
            format!("{:?}", task.verify_level), format!("{:?}", task.source_handling),
            format!("{:?}", task.status), format!("{:?}", task.state),
            task.total_bytes as i64, task.processed_bytes as i64,
            task.file_count as i64, task.processed_files as i64, task.speed_bps as i64,
            task.started_at, task.finished_at, task.snapshot_id, task.error_message,
            task.started_at.unwrap_or(chrono::Utc::now().timestamp()),
        ],
    )?;
    Ok(())
}

fn load_snapshot(conn: &Connection, id: &str) -> AppResult<Option<crate::domain::models::RollbackSnapshot>> {
    let mut stmt = conn.prepare(
        "SELECT id, task_id, tool, source_path, method, status, manifest_json, config_backup_json, created_at, used_at
         FROM rollback_snapshots WHERE id = ?1",
    )?;
    let row = stmt.query_row(rusqlite::params![id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, i64>(8)?,
            r.get::<_, Option<i64>>(9)?,
        ))
    });
    let Ok((id, task_id, tool, source_path, method, status, manifest_json, _cb, created_at, used_at)) = row else {
        return Ok(None);
    };
    let manifest: crate::domain::models::FileManifest = serde_json::from_str(&manifest_json)?;
    Ok(Some(crate::domain::models::RollbackSnapshot {
        id,
        task_id,
        tool: serde_json::from_str(&format!("\"{}\"", tool)).unwrap_or(ToolType::Docker),
        source_path,
        method: serde_json::from_str(&format!("\"{}\"", method)).unwrap_or(MigrationMethod::FileCopy),
        status: serde_json::from_str(&format!("\"{}\"", status)).unwrap_or(crate::domain::models::SnapshotStatus::Active),
        manifest,
        config_backup: None,
        created_at,
        used_at,
    }))
}

fn emit_progress(emitter: &EventEmitter, task: &MigrationTask) {
    emitter.task_progress(&TaskProgress {
        task_id: task.id.clone(),
        state: task.state,
        processed_bytes: task.processed_bytes,
        total_bytes: task.total_bytes,
        processed_files: task.processed_files,
        file_count: task.file_count,
        speed_bps: task.speed_bps,
    }).ok();
}

/// Persist a rollback snapshot row so `rollback_list_snapshots` can find it.
fn persist_snapshot(conn: &Connection, snap: &crate::domain::models::RollbackSnapshot) -> AppResult<()> {
    conn.execute(
        "INSERT OR REPLACE INTO rollback_snapshots
         (id, task_id, tool, source_path, method, status, manifest_json, config_backup_json, created_at, used_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        rusqlite::params![
            snap.id, snap.task_id, format!("{:?}", snap.tool), snap.source_path,
            format!("{:?}", snap.method), format!("{:?}", snap.status),
            serde_json::to_string(&snap.manifest)?, None::<String>,
            snap.created_at, None::<i64>,
        ],
    )?;
    Ok(())
}

/// If the source directory disappeared or was emptied by the migration
/// strategy but the copy succeeded, restore the data back into the source so
/// the tool keeps working even though the migration failed.
fn compensate_data(task: &MigrationTask) {
    let src = std::path::Path::new(&task.source_path);
    let tgt = std::path::Path::new(&task.target_path);
    let src_empty = !src.exists()
        || src
            .read_dir()
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);
    if src_empty && tgt.is_dir() {
        let _ = crate::infra::fs::copy::copy_dir_sync(tgt, src);
    }
}

/// Run a shell command via cmd.exe; returns whether it exited successfully.
fn run_shell_ok(cmd: &str) -> bool {
    crate::infra::winapi::quiet::command("cmd")
        .args(["/C", cmd])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Clamp a command output string for audit logs.
fn truncate_for_log(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() > max {
        let cut: String = s.chars().take(max).collect();
        format!("{}…", cut)
    } else if s.is_empty() {
        "(空)".to_string()
    } else {
        s.to_string()
    }
}

#[allow(dead_code)]
fn _unused(_d: &ManagedDirectory) {}