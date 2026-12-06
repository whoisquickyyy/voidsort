use crate::db::Database;
use crate::executor;
use crate::models::RuleAction;
use crate::scanner;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use tokio::time::Instant;

const TEMP_EXTENSIONS: &[&str] = &["crdownload", "part", "tmp", "opdownload", "download"];
const DEBOUNCE_DURATION: Duration = Duration::from_millis(2500);

#[derive(Debug)]
pub enum WatcherCommand {
    SyncFolders(Vec<PathBuf>),
}

#[derive(Clone)]
pub struct WatcherManager {
    cmd_tx: mpsc::UnboundedSender<WatcherCommand>,
}

fn is_temp_or_ignored_path(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        if TEMP_EXTENSIONS.iter().any(|&t| ext.eq_ignore_ascii_case(t)) {
            return true;
        }
    }
    false
}

fn is_inside_destination_folder(
    event_path: &Path,
    watched_root: &Path,
    dest_targets: &[String],
) -> bool {
    for target in dest_targets {
        let target_path = Path::new(target);
        let full_target = if target_path.is_absolute() {
            target_path.to_path_buf()
        } else {
            watched_root.join(target_path)
        };
        if event_path.starts_with(&full_target) {
            return true;
        }
    }
    false
}

impl WatcherManager {
    pub fn start(app: AppHandle, db: Database) -> Self {
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<WatcherCommand>();
        let (fs_tx, mut fs_rx) = mpsc::unbounded_channel::<PathBuf>();

        let initial_folders: Vec<PathBuf> = db
            .get_watched_folders()
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.enabled)
            .map(|f| PathBuf::from(f.path))
            .collect();

        let _ = cmd_tx.send(WatcherCommand::SyncFolders(initial_folders));

        tauri::async_runtime::spawn(async move {
            let fs_tx_clone = fs_tx.clone();
            let mut watcher = match RecommendedWatcher::new(
                move |res: notify::Result<Event>| {
                    if let Ok(event) = res {
                        match event.kind {
                            EventKind::Create(_) | EventKind::Modify(_) => {
                                for path in event.paths {
                                    if !is_temp_or_ignored_path(&path) {
                                        let _ = fs_tx_clone.send(path);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                },
                Config::default(),
            ) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("VoidSort watcher init error: {e}");
                    return;
                }
            };

            let mut active_roots: HashSet<PathBuf> = HashSet::new();
            let mut pending_debounces: HashMap<PathBuf, Instant> = HashMap::new();

            loop {
                let next_deadline = pending_debounces.values().copied().min();

                tokio::select! {
                    Some(cmd) = cmd_rx.recv() => {
                        match cmd {
                            WatcherCommand::SyncFolders(new_folders) => {
                                let desired: HashSet<PathBuf> = new_folders.into_iter().collect();

                                for old in active_roots.difference(&desired) {
                                    let _ = watcher.unwatch(old);
                                    pending_debounces.remove(old);
                                }

                                for added in desired.difference(&active_roots) {
                                    if added.exists() && added.is_dir() {
                                        if let Err(e) = watcher.watch(added, RecursiveMode::NonRecursive) {
                                            eprintln!("Failed to watch {}: {e}", added.display());
                                        }
                                    }
                                }

                                active_roots = desired;
                            }
                        }
                    }
                    Some(changed_path) = fs_rx.recv() => {
                        // Match event to its watched root and guard against recursion
                        if let Some(root) = active_roots.iter().find(|r| {
                            changed_path.parent() == Some(r.as_path())
                        }) {
                            let dest_targets: Vec<String> = db
                                .get_rules()
                                .unwrap_or_default()
                                .into_iter()
                                .filter_map(|r| match r.action {
                                    RuleAction::MoveTo(t) => Some(t),
                                    RuleAction::Trash => None,
                                })
                                .collect();

                            if !is_inside_destination_folder(&changed_path, root, &dest_targets) {
                                pending_debounces.insert(root.clone(), Instant::now() + DEBOUNCE_DURATION);
                            }
                        }
                    }
                    _ = async {
                        if let Some(deadline) = next_deadline {
                            tokio::time::sleep_until(deadline).await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {
                        let now = Instant::now();
                        let ready_roots: Vec<PathBuf> = pending_debounces
                            .iter()
                            .filter(|&(_, &deadline)| deadline <= now)
                            .map(|(p, _)| p.clone())
                            .collect();

                        for root in ready_roots {
                            pending_debounces.remove(&root);
                            if !active_roots.contains(&root) {
                                continue;
                            }
                            if let Ok(rules) = db.get_rules() {
                                if let Ok(plan) = scanner::scan_directory(&root, &rules, Some(1)) {
                                    if plan.move_count > 0 || plan.duplicate_count > 0 {
                                        if let Ok(res) = executor::execute_plan(Some(&app), &db, &plan) {
                                            let _ = app.emit("watcher-sorted", &res);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        Self { cmd_tx }
    }

    pub fn sync_from_db(&self, db: &Database) -> Result<(), String> {
        let folders = db
            .get_watched_folders()?
            .into_iter()
            .filter(|f| f.enabled)
            .map(|f| PathBuf::from(f.path))
            .collect();
        self.cmd_tx
            .send(WatcherCommand::SyncFolders(folders))
            .map_err(|e| format!("Watcher channel closed: {e}"))
    }
}
