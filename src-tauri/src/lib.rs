mod api;
mod domain;
mod error;
mod infra;
mod services;

use std::sync::Arc;

use tauri::Manager;

use api::commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // The database is opened inside AppState::new (see api::commands).
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let emitter = crate::api::events::EventEmitter::new(app.handle().clone());
            let state = Arc::new(AppState::new(emitter));
            {
                let conn = state.db.lock();
                let _ = crate::services::task::mark_interrupted_on_startup(&conn);
            }
            app.manage(state);

            // Background disk-threshold monitor: periodically check free-space
            // percentages and emit an alert event once per drive until it
            // recovers. Uses try_lock so a long-running migration holding the
            // DB lock never stalls the monitor.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut alerted: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                loop {
                    let interval = {
                        let s = handle.state::<Arc<AppState>>();
                        let secs = s.settings.read().dashboard_refresh_seconds;
                        secs.max(5) as u64
                    };
                    tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                    let state = handle.state::<Arc<AppState>>();
                    let threshold = state.settings.read().alert_threshold_percent;
                    let disks = crate::infra::winapi::disk::list_disks().unwrap_or_default();
                    for d in disks.iter().filter(|d| !d.unavailable && d.total_bytes > 0) {
                        let free_pct = ((d.free_bytes * 100) / d.total_bytes) as u8;
                        if free_pct < threshold && !alerted.contains(&d.drive_letter) {
                            alerted.insert(d.drive_letter.clone());
                            let _ = state.emitter.alert_disk_threshold(&d.drive_letter, free_pct);
                            if let Some(conn) = state.db.try_lock() {
                                let _ = crate::domain::audit::logger::log_info(
                                    &conn,
                                    "disk_threshold",
                                    &d.drive_letter,
                                    &format!(
                                        "可用空间 {}% 低于告警阈值 {}%",
                                        free_pct, threshold
                                    ),
                                    None,
                                );
                            }
                        } else if free_pct >= threshold {
                            alerted.remove(&d.drive_letter);
                        }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // system
            api::commands::system_check_admin,
            api::commands::system_restart_as_admin,
            api::commands::system_list_disks,
            api::commands::system_app_meta,
            // scan
            api::commands::scan_default,

            api::commands::scan_get_cached,
            api::commands::scan_refresh,
            api::commands::rescan_tool,
            // migrate
            api::commands::migrate_precheck,
            api::commands::migrate_detect_occupancy,
            api::commands::migrate_kill_processes,
            api::commands::migrate_start,
            api::commands::migrate_cancel,
            api::commands::migrate_retry,
            api::commands::migrate_resume,
            // task
            api::commands::task_list,
            api::commands::task_detail,
            api::commands::task_log,
            api::commands::task_export_log,
            // rollback
            api::commands::rollback_list_snapshots,
            api::commands::rollback_execute,
            api::commands::rollback_verify_snapshot,
            api::commands::rollback_cleanup,

            // settings
            api::commands::settings_get,
            api::commands::settings_update,
            api::commands::settings_protected_paths_add,
            api::commands::settings_protected_paths_remove,
            api::commands::settings_protected_paths_list,
            // tool specs
            api::commands::tool_specs_get,
            api::commands::tool_specs_import,
            // env
            api::commands::env_list,
            api::commands::env_detail,
            api::commands::env_health_check,
            api::commands::env_migrate,
            api::commands::env_restore,
            api::commands::env_cleanup,
            api::commands::dir_clear,
            // cleanup (batch 2)
            api::commands::cleanup_preview,
            api::commands::cleanup_execute,
            // resolver (batch 3)
            api::commands::resolve_tool_paths,
            // dashboard
            api::commands::dashboard_overview,
            // onboarding
            api::commands::onboarding_check,
            api::commands::onboarding_complete,
            api::commands::onboarding_suggestions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
