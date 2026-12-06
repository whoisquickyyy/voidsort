use crate::db::Database;
use crate::models::{
    ExecutionResult, FileAction, SortPlan, SortProgressEvent, UndoResult,
};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;
use walkdir::WalkDir;

fn resolve_unique_path(target: &Path) -> PathBuf {
    if !target.exists() {
        return target.to_path_buf();
    }

    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = target.extension().and_then(|e| e.to_str());

    let mut counter = 1u32;
    loop {
        let candidate_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem}_{counter}.{e}"),
            _ => format!("{stem}_{counter}"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

fn resolve_unique_dir_path(target: &Path) -> PathBuf {
    if !target.exists() {
        return target.to_path_buf();
    }

    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("folder");

    let mut counter = 1u32;
    loop {
        let candidate = parent.join(format!("{name}_{counter}"));
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

pub fn safe_move_file(src: &Path, desired_dest: &Path) -> Result<PathBuf, String> {
    if !src.exists() {
        return Err(format!("Source file not found: {}", src.display()));
    }

    if let Some(parent) = desired_dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create target directory {}: {e}", parent.display()))?;
    }

    let final_dest = resolve_unique_path(desired_dest);
    let src_size = fs::metadata(src)
        .map_err(|e| format!("Failed to read metadata for {}: {e}", src.display()))?
        .len();

    match fs::rename(src, &final_dest) {
        Ok(()) => Ok(final_dest),
        Err(rename_err) => {
            let copied_bytes = fs::copy(src, &final_dest).map_err(|copy_err| {
                format!(
                    "Rename failed ({rename_err}); cross-device copy failed ({copy_err}) for {}",
                    src.display()
                )
            })?;

            let dest_size = fs::metadata(&final_dest)
                .map(|m| m.len())
                .unwrap_or(0);

            if copied_bytes != src_size || dest_size != src_size {
                let _ = fs::remove_file(&final_dest);
                return Err(format!(
                    "Size verification failed after copy for {} (expected {src_size}, got {dest_size})",
                    src.display()
                ));
            }

            fs::remove_file(src).map_err(|rm_err| {
                format!(
                    "Copied to {} but failed to remove source {}: {rm_err}",
                    final_dest.display(),
                    src.display()
                )
            })?;

            Ok(final_dest)
        }
    }
}

pub fn safe_move_dir(src: &Path, desired_dest: &Path) -> Result<PathBuf, String> {
    if !src.exists() || !src.is_dir() {
        return Err(format!("Source directory not found: {}", src.display()));
    }

    if let Some(parent) = desired_dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create target directory {}: {e}", parent.display()))?;
    }

    let final_dest = resolve_unique_dir_path(desired_dest);

    match fs::rename(src, &final_dest) {
        Ok(()) => Ok(final_dest),
        Err(rename_err) => {
            // Cross-device recursive copy + verify + remove_dir_all
            fs::create_dir_all(&final_dest).map_err(|e| {
                format!(
                    "Rename failed ({rename_err}); failed to create {}: {e}",
                    final_dest.display()
                )
            })?;

            for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
                let Ok(rel) = entry.path().strip_prefix(src) else {
                    continue;
                };
                if rel.as_os_str().is_empty() {
                    continue;
                }
                let target_item = final_dest.join(rel);
                if entry.file_type().is_dir() {
                    fs::create_dir_all(&target_item)
                        .map_err(|e| format!("Failed to create dir {}: {e}", target_item.display()))?;
                } else if entry.file_type().is_file() {
                    if let Some(p) = target_item.parent() {
                        fs::create_dir_all(p).ok();
                    }
                    let src_len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    let copied = fs::copy(entry.path(), &target_item).map_err(|e| {
                        format!("Failed to copy {}: {e}", entry.path().display())
                    })?;
                    if copied != src_len {
                        return Err(format!(
                            "Size mismatch copying {} (expected {src_len}, got {copied})",
                            entry.path().display()
                        ));
                    }
                }
            }

            fs::remove_dir_all(src).map_err(|e| {
                format!(
                    "Copied directory to {} but failed to remove source {}: {e}",
                    final_dest.display(),
                    src.display()
                )
            })?;

            Ok(final_dest)
        }
    }
}

pub fn execute_plan(
    app: Option<&AppHandle>,
    db: &Database,
    plan: &SortPlan,
) -> Result<ExecutionResult, String> {
    let session_id = Uuid::new_v4().to_string();
    let actionable: Vec<_> = plan
        .operations
        .iter()
        .filter(|op| op.action != FileAction::Skip)
        .collect();

    let total = actionable.len();
    let mut moved = 0usize;
    let mut trashed_duplicates = 0usize;
    let mut errors = Vec::new();

    for (idx, op) in actionable.iter().enumerate() {
        let current = idx + 1;
        if let Some(app_handle) = app {
            let _ = app_handle.emit(
                "sort-progress",
                SortProgressEvent {
                    session_id: session_id.clone(),
                    current,
                    total,
                    current_file: op.file_name.clone(),
                    status: match op.action {
                        FileAction::Move => {
                            if op.is_dir {
                                "MOVING_DIR".to_string()
                            } else {
                                "MOVING".to_string()
                            }
                        }
                        FileAction::TrashDuplicate => "TRASHING_DUPLICATE".to_string(),
                        FileAction::Skip => "SKIPPING".to_string(),
                    },
                },
            );
        }

        let src = Path::new(&op.source_path);
        let timestamp = Utc::now().to_rfc3339();

        match op.action {
            FileAction::Move => {
                let Some(ref target_str) = op.target_path else {
                    errors.push(format!("Missing target path for {}", op.source_path));
                    continue;
                };
                let move_res = if op.is_dir {
                    safe_move_dir(src, Path::new(target_str))
                } else {
                    safe_move_file(src, Path::new(target_str))
                };

                match move_res {
                    Ok(actual_dest) => {
                        let dest_str = actual_dest.to_string_lossy().to_string();
                        let action_type = if op.is_dir { "MOVE_DIR" } else { "MOVE" };
                        if let Err(e) = db.insert_history(
                            &session_id,
                            &op.source_path,
                            &dest_str,
                            action_type,
                            op.file_size,
                            &timestamp,
                        ) {
                            errors.push(format!("History DB error: {e}"));
                        }
                        moved += 1;
                    }
                    Err(e) => errors.push(e),
                }
            }
            FileAction::TrashDuplicate => match trash::delete(src) {
                Ok(()) => {
                    if let Err(e) = db.insert_history(
                        &session_id,
                        &op.source_path,
                        "TRASH",
                        "TRASH_DUPLICATE",
                        op.file_size,
                        &timestamp,
                    ) {
                        errors.push(format!("History DB error: {e}"));
                    }
                    trashed_duplicates += 1;
                }
                Err(e) => {
                    errors.push(format!("Failed to trash {}: {e}", op.source_path));
                }
            },
            FileAction::Skip => {}
        }
    }

    if let Some(app_handle) = app {
        let _ = app_handle.emit(
            "sort-progress",
            SortProgressEvent {
                session_id: session_id.clone(),
                current: total,
                total,
                current_file: String::new(),
                status: "COMPLETED".to_string(),
            },
        );
    }

    Ok(ExecutionResult {
        session_id,
        moved,
        trashed_duplicates,
        errors,
    })
}

pub fn undo_last_session(db: &Database) -> Result<UndoResult, String> {
    let records = db.get_last_session_records()?;
    if records.is_empty() {
        return Err("No history session available to undo".to_string());
    }

    let session_id = records[0].session_id.clone();
    let mut restored = 0usize;
    let mut errors = Vec::new();

    for rec in records {
        if rec.action_type == "MOVE" || rec.action_type == "MOVE_DIR" {
            let current_loc = Path::new(&rec.new_path);
            let original_loc = Path::new(&rec.old_path);
            if !current_loc.exists() {
                errors.push(format!(
                    "Cannot restore {}: item no longer exists at {}",
                    rec.old_path, rec.new_path
                ));
                continue;
            }
            let res = if rec.action_type == "MOVE_DIR" {
                safe_move_dir(current_loc, original_loc)
            } else {
                safe_move_file(current_loc, original_loc)
            };
            match res {
                Ok(_) => restored += 1,
                Err(e) => errors.push(e),
            }
        } else if rec.action_type == "TRASH_DUPLICATE" {
            errors.push(format!(
                "Duplicate {} was moved to OS Trash; restore manually from Recycle Bin if needed",
                rec.old_path
            ));
        }
    }

    db.delete_session_records(&session_id)?;

    Ok(UndoResult {
        session_id,
        restored,
        errors,
    })
}
