use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TargetKind {
    #[default]
    Files,
    Folders,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuleConditions {
    #[serde(default)]
    pub extensions: Vec<String>,
    pub name_contains: Option<String>,
    pub min_size_bytes: Option<u64>,
    pub max_size_bytes: Option<u64>,
    pub min_age_days: Option<u64>,
    #[serde(default)]
    pub target_kind: TargetKind,
    #[serde(default)]
    pub folder_contains_ext: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "target")]
pub enum RuleAction {
    MoveTo(String),
    Trash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub priority: i32,
    pub conditions: RuleConditions,
    pub action: RuleAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum FileAction {
    Move,
    TrashDuplicate,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedOperation {
    pub id: String,
    pub file_name: String,
    pub source_path: String,
    pub target_path: Option<String>,
    pub action: FileAction,
    pub reason: String,
    pub rule_name: Option<String>,
    pub file_size: u64,
    pub hash: Option<String>,
    #[serde(default)]
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortPlan {
    pub root_dir: String,
    pub scanned_at: String,
    pub total_files: usize,
    pub move_count: usize,
    pub duplicate_count: usize,
    pub skip_count: usize,
    pub total_bytes_to_process: u64,
    pub operations: Vec<PlannedOperation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: i64,
    pub session_id: String,
    pub old_path: String,
    pub new_path: String,
    pub action_type: String,
    pub file_size: u64,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedFolder {
    pub id: i64,
    pub path: String,
    pub enabled: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortProgressEvent {
    pub session_id: String,
    pub current: usize,
    pub total: usize,
    pub current_file: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStats {
    pub total_sorted_files: i64,
    pub total_bytes_organized: i64,
    pub total_duplicates_removed: i64,
    pub last_session_id: Option<String>,
    pub can_undo: bool,
    pub recent_history: Vec<HistoryRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionResult {
    pub session_id: String,
    pub moved: usize,
    pub trashed_duplicates: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub session_id: String,
    pub restored: usize,
    pub errors: Vec<String>,
}
