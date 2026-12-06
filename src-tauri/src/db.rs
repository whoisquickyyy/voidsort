use crate::models::{
    AppStats, HistoryRecord, RuleAction, RuleConditions, SortRule, TargetKind, WatchedFolder,
};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn init(app_data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("Failed to create app_data_dir: {e}"))?;

        let db_path = app_data_dir.join("voidsort.db");
        let conn =
            Connection::open(&db_path).map_err(|e| format!("Failed to open SQLite db: {e}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS rules (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                priority INTEGER NOT NULL DEFAULT 100,
                conditions_json TEXT NOT NULL,
                action_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                old_path TEXT NOT NULL,
                new_path TEXT NOT NULL,
                action_type TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                timestamp TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_history_session ON history(session_id);

            CREATE TABLE IF NOT EXISTS watched_folders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                enabled INTEGER NOT NULL DEFAULT 0,
                is_default INTEGER NOT NULL DEFAULT 0
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize database schema: {e}"))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        db.seed_default_rules()?;
        db.seed_default_watchlist()?;

        Ok(db)
    }

    fn seed_default_rules(&self) -> Result<(), String> {
        let defaults = vec![
            // Folder-level smart presets
            SortRule {
                id: "preset-folder-projects".to_string(),
                name: "Folder: Creative & DAW Projects".to_string(),
                enabled: true,
                priority: 5,
                conditions: RuleConditions {
                    target_kind: TargetKind::Folders,
                    folder_contains_ext: vec![
                        "aep".into(),
                        "aepx".into(),
                        "prproj".into(),
                        "flp".into(),
                        "als".into(),
                        "psd".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Projects/Creative_&_DAW".to_string()),
            },
            SortRule {
                id: "preset-folder-apps".to_string(),
                name: "Folder: Unpacked Apps & Tools".to_string(),
                enabled: true,
                priority: 8,
                conditions: RuleConditions {
                    target_kind: TargetKind::Folders,
                    folder_contains_ext: vec![
                        "exe".into(),
                        "msi".into(),
                        "bat".into(),
                        "cmd".into(),
                        "dll".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Apps_&_Tools".to_string()),
            },
            SortRule {
                id: "preset-folder-packs".to_string(),
                name: "Folder: FX & LUT Packs".to_string(),
                enabled: true,
                priority: 9,
                conditions: RuleConditions {
                    target_kind: TargetKind::Folders,
                    folder_contains_ext: vec![
                        "cube".into(),
                        "ffx".into(),
                        "prfpset".into(),
                        "mogrt".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Creative/Packs".to_string()),
            },
            SortRule {
                id: "preset-folder-samples".to_string(),
                name: "Folder: Audio & Sample Packs".to_string(),
                enabled: true,
                priority: 42,
                conditions: RuleConditions {
                    target_kind: TargetKind::Folders,
                    folder_contains_ext: vec![
                        "wav".into(),
                        "mp3".into(),
                        "mid".into(),
                        "flac".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Audio/Sample_Packs".to_string()),
            },
            // File-level presets
            SortRule {
                id: "preset-screenshots".to_string(),
                name: "Screenshots".to_string(),
                enabled: true,
                priority: 10,
                conditions: RuleConditions {
                    extensions: vec![
                        "png".into(),
                        "jpg".into(),
                        "jpeg".into(),
                        "webp".into(),
                    ],
                    name_contains: Some("screenshot".into()),
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Images/Screenshots".to_string()),
            },
            SortRule {
                id: "preset-torrents".to_string(),
                name: "Torrents".to_string(),
                enabled: true,
                priority: 15,
                conditions: RuleConditions {
                    extensions: vec!["torrent".into()],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Torrents".to_string()),
            },
            SortRule {
                id: "preset-adobe-fx".to_string(),
                name: "Adobe & Video FX".to_string(),
                enabled: true,
                priority: 18,
                conditions: RuleConditions {
                    extensions: vec![
                        "aep".into(),
                        "aepx".into(),
                        "ffx".into(),
                        "prproj".into(),
                        "prfpset".into(),
                        "mogrt".into(),
                        "psd".into(),
                        "ai".into(),
                        "cube".into(),
                        "look".into(),
                        "3dl".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Creative/Adobe_&_FX".to_string()),
            },
            SortRule {
                id: "preset-installers".to_string(),
                name: "Installers".to_string(),
                enabled: true,
                priority: 20,
                conditions: RuleConditions {
                    extensions: vec![
                        "exe".into(),
                        "msi".into(),
                        "dmg".into(),
                        "pkg".into(),
                        "deb".into(),
                        "rpm".into(),
                        "appimage".into(),
                        "msix".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Installers".to_string()),
            },
            SortRule {
                id: "preset-daw-midi".to_string(),
                name: "DAW & MIDI".to_string(),
                enabled: true,
                priority: 25,
                conditions: RuleConditions {
                    extensions: vec![
                        "mid".into(),
                        "midi".into(),
                        "flp".into(),
                        "fst".into(),
                        "als".into(),
                        "rpp".into(),
                        "sf2".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Audio/DAW_&_MIDI".to_string()),
            },
            SortRule {
                id: "preset-mods".to_string(),
                name: "Mods & Packages".to_string(),
                enabled: true,
                priority: 28,
                conditions: RuleConditions {
                    extensions: vec![
                        "jar".into(),
                        "mrpack".into(),
                        "mcpack".into(),
                        "mcworld".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Games/Mods".to_string()),
            },
            SortRule {
                id: "preset-archives".to_string(),
                name: "Archives".to_string(),
                enabled: true,
                priority: 30,
                conditions: RuleConditions {
                    extensions: vec![
                        "zip".into(),
                        "rar".into(),
                        "7z".into(),
                        "tar".into(),
                        "gz".into(),
                        "bz2".into(),
                        "xz".into(),
                        "iso".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Archives".to_string()),
            },
            SortRule {
                id: "preset-audio".to_string(),
                name: "Audio".to_string(),
                enabled: true,
                priority: 40,
                conditions: RuleConditions {
                    extensions: vec![
                        "mp3".into(),
                        "wav".into(),
                        "flac".into(),
                        "aac".into(),
                        "ogg".into(),
                        "m4a".into(),
                        "opus".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Audio".to_string()),
            },
            SortRule {
                id: "preset-documents".to_string(),
                name: "Documents".to_string(),
                enabled: true,
                priority: 50,
                conditions: RuleConditions {
                    extensions: vec![
                        "pdf".into(),
                        "doc".into(),
                        "docx".into(),
                        "xls".into(),
                        "xlsx".into(),
                        "ppt".into(),
                        "pptx".into(),
                        "txt".into(),
                        "md".into(),
                        "csv".into(),
                        "rtf".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Documents".to_string()),
            },
            SortRule {
                id: "preset-media".to_string(),
                name: "Media".to_string(),
                enabled: true,
                priority: 60,
                conditions: RuleConditions {
                    extensions: vec![
                        "mp4".into(),
                        "mkv".into(),
                        "mov".into(),
                        "avi".into(),
                        "webm".into(),
                        "jpg".into(),
                        "jpeg".into(),
                        "png".into(),
                        "gif".into(),
                        "webp".into(),
                        "svg".into(),
                        "heic".into(),
                    ],
                    ..Default::default()
                },
                action: RuleAction::MoveTo("Media".to_string()),
            },
        ];

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for rule in defaults {
            let cond_json = serde_json::to_string(&rule.conditions).map_err(|e| e.to_string())?;
            let act_json = serde_json::to_string(&rule.action).map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT OR IGNORE INTO rules (id, name, enabled, priority, conditions_json, action_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    rule.id,
                    rule.name,
                    if rule.enabled { 1 } else { 0 },
                    rule.priority,
                    cond_json,
                    act_json
                ],
            )
            .map_err(|e| e.to_string())?;
        }

        Ok(())
    }

    fn seed_default_watchlist(&self) -> Result<(), String> {
        let count: i64 = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.query_row("SELECT COUNT(*) FROM watched_folders", [], |row| row.get(0))
                .map_err(|e| e.to_string())?
        };

        if count > 0 {
            return Ok(());
        }

        if let Some(downloads) = dirs::download_dir() {
            let path_str = downloads.to_string_lossy().to_string();
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT OR IGNORE INTO watched_folders (path, enabled, is_default) VALUES (?1, 0, 1)",
                params![path_str],
            )
            .map_err(|e| e.to_string())?;
        }

        Ok(())
    }

    pub fn get_rules(&self) -> Result<Vec<SortRule>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, enabled, priority, conditions_json, action_json FROM rules ORDER BY priority ASC, name ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let name: String = row.get(1)?;
                let enabled: i64 = row.get(2)?;
                let priority: i32 = row.get(3)?;
                let cond_str: String = row.get(4)?;
                let act_str: String = row.get(5)?;

                let conditions: RuleConditions = serde_json::from_str(&cond_str)
                    .map_err(|e| rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e)))?;
                let action: RuleAction = serde_json::from_str(&act_str)
                    .map_err(|e| rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e)))?;

                Ok(SortRule {
                    id,
                    name,
                    enabled: enabled != 0,
                    priority,
                    conditions,
                    action,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut rules = Vec::new();
        for r in rows {
            rules.push(r.map_err(|e| e.to_string())?);
        }
        Ok(rules)
    }

    pub fn save_rule(&self, rule: SortRule) -> Result<(), String> {
        let cond_json = serde_json::to_string(&rule.conditions).map_err(|e| e.to_string())?;
        let act_json = serde_json::to_string(&rule.action).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO rules (id, name, enabled, priority, conditions_json, action_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                enabled = excluded.enabled,
                priority = excluded.priority,
                conditions_json = excluded.conditions_json,
                action_json = excluded.action_json",
            params![
                rule.id,
                rule.name,
                if rule.enabled { 1 } else { 0 },
                rule.priority,
                cond_json,
                act_json
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn delete_rule(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM rules WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_watched_folders(&self) -> Result<Vec<WatchedFolder>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, path, enabled, is_default FROM watched_folders ORDER BY is_default DESC, id ASC")
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                Ok(WatchedFolder {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    enabled: row.get::<_, i64>(2)? != 0,
                    is_default: row.get::<_, i64>(3)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| e.to_string())?);
        }
        Ok(list)
    }

    pub fn toggle_watched_folder(
        &self,
        path: &str,
        enabled: bool,
    ) -> Result<Vec<WatchedFolder>, String> {
        {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT INTO watched_folders (path, enabled, is_default)
                 VALUES (?1, ?2, 0)
                 ON CONFLICT(path) DO UPDATE SET enabled = excluded.enabled",
                params![path, if enabled { 1 } else { 0 }],
            )
            .map_err(|e| e.to_string())?;
        }
        self.get_watched_folders()
    }

    pub fn remove_watched_folder(&self, path: &str) -> Result<Vec<WatchedFolder>, String> {
        {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM watched_folders WHERE path = ?1", params![path])
                .map_err(|e| e.to_string())?;
        }
        self.get_watched_folders()
    }

    pub fn insert_history(
        &self,
        session_id: &str,
        old_path: &str,
        new_path: &str,
        action_type: &str,
        file_size: u64,
        timestamp: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO history (session_id, old_path, new_path, action_type, file_size, timestamp)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session_id,
                old_path,
                new_path,
                action_type,
                file_size as i64,
                timestamp
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_last_session_records(&self) -> Result<Vec<HistoryRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let last_session: Option<String> = conn
            .query_row(
                "SELECT session_id FROM history ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .ok();

        let Some(session_id) = last_session else {
            return Ok(Vec::new());
        };

        let mut stmt = conn
            .prepare(
                "SELECT id, session_id, old_path, new_path, action_type, file_size, timestamp
                 FROM history
                 WHERE session_id = ?1
                 ORDER BY id DESC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![session_id], |row| {
                Ok(HistoryRecord {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    old_path: row.get(2)?,
                    new_path: row.get(3)?,
                    action_type: row.get(4)?,
                    file_size: row.get::<_, i64>(5)? as u64,
                    timestamp: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut records = Vec::new();
        for r in rows {
            records.push(r.map_err(|e| e.to_string())?);
        }
        Ok(records)
    }

    pub fn delete_session_records(&self, session_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM history WHERE session_id = ?1",
            params![session_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_stats(&self) -> Result<AppStats, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let total_sorted_files: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM history WHERE action_type IN ('MOVE', 'MOVE_DIR')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_duplicates_removed: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM history WHERE action_type = 'TRASH_DUPLICATE'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_bytes_organized: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(file_size), 0) FROM history",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let last_session_id: Option<String> = conn
            .query_row(
                "SELECT session_id FROM history ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok();

        let mut stmt = conn
            .prepare(
                "SELECT id, session_id, old_path, new_path, action_type, file_size, timestamp
                 FROM history ORDER BY id DESC LIMIT 50",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                Ok(HistoryRecord {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    old_path: row.get(2)?,
                    new_path: row.get(3)?,
                    action_type: row.get(4)?,
                    file_size: row.get::<_, i64>(5)? as u64,
                    timestamp: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut recent_history = Vec::new();
        for r in rows {
            recent_history.push(r.map_err(|e| e.to_string())?);
        }

        Ok(AppStats {
            total_sorted_files,
            total_bytes_organized,
            total_duplicates_removed,
            can_undo: last_session_id.is_some(),
            last_session_id,
            recent_history,
        })
    }
}
