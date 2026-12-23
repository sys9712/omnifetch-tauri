#[cfg(target_os = "android")]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Listener, Manager};

mod auth_cookies;
mod binary_manager;
mod commands;
mod db;
mod debug_log;
mod engine;
mod error_mapper;
mod models;
mod queue;
mod threads_extractor;
mod tray;
mod ytdlp_args;

use commands::AppContext;
use db::AppDatabase;
use debug_log::DebugLogService;
use queue::DownloadQueueManager;

fn resolve_default_download_dir() -> String {
    #[cfg(target_os = "android")]
    {
        let pub_dl = PathBuf::from("/storage/emulated/0/Download/OmniFetch");
        if std::fs::create_dir_all(&pub_dl).is_ok() {
            return pub_dl.to_string_lossy().into_owned();
        }
    }
    if let Some(dl) = dirs::download_dir() {
        let dir = dl.join("OmniFetch");
        let _ = std::fs::create_dir_all(&dir);
        return dir.to_string_lossy().into_owned();
    }
    std::env::temp_dir()
        .join("OmniFetch")
        .to_string_lossy()
        .into_owned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    // 桌面端單一實體鎖定：避免同時開啟多個視窗衝突；重複啟動時自動喚醒並聚焦既有主視窗
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
        // 若第二次啟動時帶有外部網址參數，轉發至前端自動填入解析
        if let Some(url_arg) = argv
            .iter()
            .skip(1)
            .find(|a| a.starts_with("http://") || a.starts_with("https://"))
        {
            use tauri::Emitter;
            let _ = app.emit("sharedUrl", serde_json::json!({ "url": url_arg }));
        }
    }));

    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_omnifetch_android::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("omnifetch"));

            let logger = DebugLogService::new(&app_data_dir);
            let db = Arc::new(AppDatabase::open(&app_data_dir).map_err(std::io::Error::other)?);
            let default_download_dir = resolve_default_download_dir();
            let queue = DownloadQueueManager::new(db.clone(), logger.clone(), app_data_dir.clone());

            let ctx = AppContext {
                db,
                queue: queue.clone(),
                logger: logger.clone(),
                app_data_dir,
                default_download_dir,
                minimize_to_tray: Mutex::new(cfg!(desktop)),
            };

            let loaded_settings = commands::load_or_default_settings(&ctx);
            logger.set_enabled(loaded_settings.debug_mode);
            queue.update_preferences(
                loaded_settings.max_concurrent_downloads,
                loaded_settings.enable_notifications,
            );
            if let Ok(mut m) = ctx.minimize_to_tray.lock() {
                *m = loaded_settings.minimize_to_tray;
            }

            app.manage(queue.clone());
            app.manage(ctx);

            #[cfg(desktop)]
            {
                let _ = tray::setup_tray(app.handle());
            }

            // Forward mobile DownloadForegroundService progress events to DownloadQueueManager
            let handle_for_listener = app.handle().clone();
            let queue_for_listener = queue;
            app.listen("downloadProgress", move |event| {
                if let Ok(payload) = serde_json::from_str::<serde_json::Value>(event.payload()) {
                    queue_for_listener.handle_mobile_progress_event(&handle_for_listener, payload);
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let minimize = window
                        .app_handle()
                        .try_state::<AppContext>()
                        .and_then(|ctx| ctx.minimize_to_tray.lock().ok().map(|g| *g))
                        .unwrap_or(false);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
            #[cfg(not(desktop))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            commands::check_engine_status,
            commands::setup_engine_cmd,
            commands::update_engine_cmd,
            commands::fetch_metadata_cmd,
            commands::enqueue_downloads,
            commands::get_tasks,
            commands::pause_task,
            commands::resume_task,
            commands::cancel_task,
            commands::remove_task,
            commands::clear_history,
            commands::clear_finished_queue,
            commands::get_settings,
            commands::save_settings,
            commands::detect_browsers,
            commands::list_browser_profiles,
            commands::open_macos_privacy_settings,
            commands::get_cookie_domain_stats,
            commands::scan_downloads_cookies_txt,
            commands::analyze_cookies_file,
            commands::import_cookies_text,
            commands::sync_browser_cookies,
            commands::clear_login_cookies,
            commands::get_debug_log_path,
            commands::read_debug_logs,
            commands::export_debug_logs,
            commands::clear_debug_logs,
            commands::open_local_path,
            commands::is_desktop_platform,
            commands::consume_shared_url,
            commands::report_mobile_progress,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
