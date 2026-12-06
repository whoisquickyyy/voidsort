mod commands;
mod db;
mod executor;
mod models;
mod scanner;
mod watcher;

use db::Database;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WindowEvent,
};
use watcher::WatcherManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app_data_dir");
            let db = Database::init(&app_data_dir).expect("failed to initialize SQLite database");
            let watcher = WatcherManager::start(app.handle().clone(), db.clone());

            app.manage(db.clone());
            app.manage(watcher);

            // Build System Tray
            let open_item = MenuItem::with_id(app, "open", "Open VoidSort", true, None::<&str>)?;
            let sort_dl_item =
                MenuItem::with_id(app, "sort_downloads", "Sort Downloads Now", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &sort_dl_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new().menu(&menu).tooltip("VoidSort Daemon");
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            tray_builder
                .on_menu_event(move |app_handle, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "sort_downloads" => {
                        let handle = app_handle.clone();
                        let db_clone = app_handle.state::<Database>().inner().clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            if let Some(dl_dir) = dirs::download_dir() {
                                if let Ok(rules) = db_clone.get_rules() {
                                    if let Ok(plan) =
                                        scanner::scan_directory(&dl_dir, &rules, Some(1))
                                    {
                                        if plan.move_count > 0 || plan.duplicate_count > 0 {
                                            if let Ok(res) = executor::execute_plan(
                                                Some(&handle),
                                                &db_clone,
                                                &plan,
                                            ) {
                                                let _ = handle.emit("watcher-sorted", &res);
                                            }
                                        }
                                    }
                                }
                            }
                        });
                    }
                    "quit" => {
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle();
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::scan_directory,
            commands::execute_plan,
            commands::undo_last,
            commands::get_rules,
            commands::save_rule,
            commands::delete_rule,
            commands::get_watched_folders,
            commands::toggle_watch_folder,
            commands::remove_watch_folder,
            commands::get_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
