use crate::db::Database;
use crate::executor;
use crate::models::{
    AppStats, ExecutionResult, SortPlan, SortRule, UndoResult, WatchedFolder,
};
use crate::scanner;
use crate::watcher::WatcherManager;
use std::path::PathBuf;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn scan_directory(
    db: State<'_, Database>,
    path: String,
    max_depth: Option<usize>,
) -> Result<SortPlan, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || {
        let rules = db.get_rules()?;
        scanner::scan_directory(&PathBuf::from(path), &rules, max_depth)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub async fn execute_plan(
    app: AppHandle,
    db: State<'_, Database>,
    plan: SortPlan,
) -> Result<ExecutionResult, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || executor::execute_plan(Some(&app), &db, &plan))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub async fn undo_last(db: State<'_, Database>) -> Result<UndoResult, String> {
    let db = db.inner().clone();
    tokio::task::spawn_blocking(move || executor::undo_last_session(&db))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub fn get_rules(db: State<'_, Database>) -> Result<Vec<SortRule>, String> {
    db.get_rules()
}

#[tauri::command]
pub fn save_rule(db: State<'_, Database>, rule: SortRule) -> Result<Vec<SortRule>, String> {
    db.save_rule(rule)?;
    db.get_rules()
}

#[tauri::command]
pub fn delete_rule(db: State<'_, Database>, id: String) -> Result<Vec<SortRule>, String> {
    db.delete_rule(&id)?;
    db.get_rules()
}

#[tauri::command]
pub fn get_watched_folders(db: State<'_, Database>) -> Result<Vec<WatchedFolder>, String> {
    db.get_watched_folders()
}

#[tauri::command]
pub fn toggle_watch_folder(
    db: State<'_, Database>,
    watcher: State<'_, WatcherManager>,
    path: String,
    enabled: bool,
) -> Result<Vec<WatchedFolder>, String> {
    let list = db.toggle_watched_folder(&path, enabled)?;
    watcher.sync_from_db(&db)?;
    Ok(list)
}

#[tauri::command]
pub fn remove_watch_folder(
    db: State<'_, Database>,
    watcher: State<'_, WatcherManager>,
    path: String,
) -> Result<Vec<WatchedFolder>, String> {
    let list = db.remove_watched_folder(&path)?;
    watcher.sync_from_db(&db)?;
    Ok(list)
}

#[tauri::command]
pub fn get_stats(db: State<'_, Database>) -> Result<AppStats, String> {
    db.get_stats()
}
