mod ai_service;
mod commands;
mod credential_service;
mod defaults;
mod document_ai_service;
mod document_service;
mod error;
mod git_service;
mod logging_service;
mod models;
mod path_security;
mod reminder_service;
mod storage;
mod system_service;
mod uncommitted_service;
mod weekly_ai_service;
mod windowing;
mod workday_service;

use storage::Storage;
use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use windowing::{setup_tray, show_main_window};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let database_path = app.path().app_data_dir()?.join("devbrief.db");
            #[cfg(debug_assertions)]
            let database_path = std::env::var_os("DEVBRIEF_TEST_DB")
                .map(std::path::PathBuf::from)
                .unwrap_or(database_path);
            let storage = Storage::open(database_path)
                .map_err(|error| Box::new(error) as Box<dyn std::error::Error>)?;
            let autostart = storage.setting_bool("autostart", false)?;
            storage.log(
                "info",
                "app.started",
                "应用已启动",
                serde_json::json!({"version": env!("CARGO_PKG_VERSION")}),
            );
            app.manage(storage);
            let autolaunch = app.autolaunch();
            let result = if autostart {
                autolaunch.enable()
            } else {
                autolaunch.disable()
            };
            if result.is_err() {
                eprintln!("Unable to synchronize autostart setting");
            }
            reminder_service::register_notification_actions(&app.handle().clone())?;
            setup_tray(app)?;
            reminder_service::start_reminder_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_today_daily_report,
            commands::save_daily_report,
            commands::archive_daily_report,
            commands::get_daily_report,
            commands::list_daily_reports,
            commands::list_daily_commits,
            commands::list_daily_uncommitted_files,
            commands::list_daily_documents,
            commands::list_report_versions,
            commands::preview_daily_generation,
            commands::generate_daily_report,
            commands::test_model_connection,
            commands::get_weekly_report,
            commands::list_weekly_reports,
            commands::get_weekly_coverage,
            commands::get_weekly_selected_dates,
            commands::save_weekly_report,
            commands::archive_weekly_report,
            commands::preview_weekly_generation,
            commands::generate_weekly_report,
            commands::export_text,
            commands::list_repositories,
            commands::save_repository,
            commands::set_repository_enabled,
            commands::delete_repository,
            commands::list_author_identities,
            commands::save_author_identity,
            commands::delete_author_identity,
            commands::get_git_status,
            commands::save_git_settings,
            commands::scan_git_commits,
            commands::get_model_settings,
            commands::save_model_settings,
            commands::save_api_key,
            commands::delete_api_key,
            commands::list_prompt_templates,
            commands::save_prompt_template,
            commands::import_documents,
            commands::list_documents,
            commands::get_document,
            commands::remove_document,
            commands::update_document_status,
            commands::preview_document_summary,
            commands::generate_document_summary,
            commands::save_document_summary,
            commands::confirm_document_summary,
            commands::get_document_policy,
            commands::save_document_policy,
            commands::scan_uncommitted_changes,
            commands::get_uncommitted_selection,
            commands::save_uncommitted_selection,
            commands::get_uncommitted_snippet,
            commands::get_uncommitted_policy,
            commands::save_uncommitted_policy,
            commands::get_workday_settings,
            commands::save_workday_weekdays,
            commands::upsert_workday_override,
            commands::delete_workday_override,
            commands::get_workday_status,
            commands::list_reminder_rules,
            commands::save_reminder_rule,
            commands::list_reminder_logs,
            commands::send_test_notification,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::get_database_path,
            commands::list_diagnostic_logs,
            commands::clear_diagnostic_logs,
            commands::export_diagnostic_logs,
            commands::backup_database,
            commands::restore_database,
        ])
        .run(tauri::generate_context!())
        .expect("DevBrief 启动失败");
}
