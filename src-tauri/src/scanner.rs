use crate::models::{
    FileAction, PlannedOperation, RuleAction, SortPlan, SortRule, TargetKind,
};
use chrono::Utc;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use walkdir::{DirEntry, WalkDir};

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "$RECYCLE.BIN",
    "System Volume Information",
    ".Trash",
    ".Spotlight-V100",
    ".fseventsd",
];

const IGNORED_FILES: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini"];

const TEMP_EXTENSIONS: &[&str] = &["crdownload", "part", "tmp", "opdownload", "download"];

fn is_ignored_dir(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    IGNORED_DIRS
        .iter()
        .any(|&d| name.eq_ignore_ascii_case(d))
}

fn is_ignored_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    if IGNORED_FILES.iter().any(|&f| name.eq_ignore_ascii_case(f)) {
        return true;
    }
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        if TEMP_EXTENSIONS.iter().any(|&t| ext.eq_ignore_ascii_case(t)) {
            return true;
        }
    }
    false
}

pub fn compute_blake3(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut reader = BufReader::with_capacity(65536, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65536];

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

fn common_conditions_match(
    rule: &SortRule,
    path: &Path,
    size: u64,
    modified: Option<SystemTime>,
) -> bool {
    let cond = &rule.conditions;

    if let Some(ref substr) = cond.name_contains {
        let trimmed = substr.trim();
        if !trimmed.is_empty() {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_lowercase();
            if !name.contains(&trimmed.to_lowercase()) {
                return false;
            }
        }
    }

    if let Some(min_size) = cond.min_size_bytes {
        if size < min_size {
            return false;
        }
    }

    if let Some(max_size) = cond.max_size_bytes {
        if size > max_size {
            return false;
        }
    }

    if let Some(min_age_days) = cond.min_age_days {
        if min_age_days > 0 {
            let Some(mod_time) = modified else {
                return false;
            };
            let age = SystemTime::now()
                .duration_since(mod_time)
                .unwrap_or(Duration::ZERO);
            if age < Duration::from_secs(min_age_days * 86_400) {
                return false;
            }
        }
    }

    true
}

fn rule_matches_file(
    rule: &SortRule,
    path: &Path,
    file_size: u64,
    modified: Option<SystemTime>,
) -> bool {
    if !rule.enabled {
        return false;
    }
    if rule.conditions.target_kind == TargetKind::Folders {
        return false;
    }

    let cond = &rule.conditions;
    if !cond.extensions.is_empty() {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        if !cond
            .extensions
            .iter()
            .any(|e| e.trim_start_matches('.').eq_ignore_ascii_case(&ext))
        {
            return false;
        }
    }

    common_conditions_match(rule, path, file_size, modified)
}

fn rule_matches_folder(
    rule: &SortRule,
    path: &Path,
    folder_size: u64,
    modified: Option<SystemTime>,
    contained_exts: &HashSet<String>,
) -> bool {
    if !rule.enabled {
        return false;
    }
    if rule.conditions.target_kind == TargetKind::Files {
        return false;
    }

    let cond = &rule.conditions;
    if !cond.folder_contains_ext.is_empty() {
        let has_any = cond.folder_contains_ext.iter().any(|e| {
            let clean = e.trim_start_matches('.').to_lowercase();
            contained_exts.contains(&clean)
        });
        if !has_any {
            return false;
        }
    }

    common_conditions_match(rule, path, folder_size, modified)
}

fn fingerprint_folder(dir: &Path) -> (u64, HashSet<String>) {
    let mut total_size = 0u64;
    let mut exts = HashSet::new();

    for entry in WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_ignored_dir(e))
        .filter_map(|e| e.ok())
        .take(500)
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total_size += meta.len();
            }
            if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                exts.insert(ext.to_lowercase());
            }
        }
    }

    (total_size, exts)
}

fn resolve_target_dir(root_dir: &Path, target: &str) -> PathBuf {
    let target_path = Path::new(target);
    if target_path.is_absolute() {
        target_path.to_path_buf()
    } else {
        root_dir.join(target_path)
    }
}

/// Returns top-level folder names under `root_dir` that are already used as rule destinations,
/// so VoidSort never moves its own output folders.
fn collect_protected_dest_roots(root_dir: &Path, rules: &[SortRule]) -> HashSet<PathBuf> {
    let mut protected = HashSet::new();
    for rule in rules {
        if let RuleAction::MoveTo(ref dest) = rule.action {
            let full = resolve_target_dir(root_dir, dest);
            if let Ok(rel) = full.strip_prefix(root_dir) {
                if let Some(first_comp) = rel.components().next() {
                    protected.insert(root_dir.join(first_comp.as_os_str()));
                }
            }
        }
    }
    protected
}

fn index_target_dir_hashes(target_dir: &Path, candidate_sizes: &HashSet<u64>) -> HashSet<String> {
    let mut hashes = HashSet::new();
    if !target_dir.exists() || candidate_sizes.is_empty() {
        return hashes;
    }

    let entries: Vec<PathBuf> = WalkDir::new(target_dir)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if candidate_sizes.contains(&meta.len()) {
                Some(e.into_path())
            } else {
                None
            }
        })
        .collect();

    let computed: Vec<String> = entries
        .par_iter()
        .filter_map(|p| compute_blake3(p).ok())
        .collect();

    for h in computed {
        hashes.insert(h);
    }
    hashes
}

pub fn scan_directory(
    root_dir: &Path,
    rules: &[SortRule],
    max_depth: Option<usize>,
) -> Result<SortPlan, String> {
    if !root_dir.exists() || !root_dir.is_dir() {
        return Err(format!(
            "Directory does not exist or is not a folder: {}",
            root_dir.display()
        ));
    }

    let mut active_rules: Vec<SortRule> = rules.iter().filter(|r| r.enabled).cloned().collect();
    active_rules.sort_by_key(|r| r.priority);

    let protected_roots = collect_protected_dest_roots(root_dir, &active_rules);
    let depth = max_depth.unwrap_or(1).max(1);

    // 1. Scan top-level folders (excluding protected VoidSort destination roots & ignored dirs)
    let candidate_dirs: Vec<PathBuf> = WalkDir::new(root_dir)
        .min_depth(1)
        .max_depth(1)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.into_path())
        .filter(|p| !protected_roots.contains(p))
        .collect();

    let dir_operations: Vec<PlannedOperation> = candidate_dirs
        .par_iter()
        .enumerate()
        .filter_map(|(idx, dir_path)| {
            let meta = fs::metadata(dir_path).ok()?;
            let modified = meta.modified().ok();
            let dir_name = dir_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("folder")
                .to_string();

            let (folder_size, contained_exts) = fingerprint_folder(dir_path);

            let matched_rule = active_rules
                .iter()
                .find(|r| rule_matches_folder(r, dir_path, folder_size, modified, &contained_exts))
                .cloned();

            let Some(rule) = matched_rule else {
                return Some(PlannedOperation {
                    id: format!("dir-{idx}"),
                    file_name: dir_name,
                    source_path: dir_path.to_string_lossy().to_string(),
                    target_path: None,
                    action: FileAction::Skip,
                    reason: "DIR // NO_RULE_MATCH".to_string(),
                    rule_name: None,
                    file_size: folder_size,
                    hash: None,
                    is_dir: true,
                });
            };

            match &rule.action {
                RuleAction::Trash => Some(PlannedOperation {
                    id: format!("dir-{idx}"),
                    file_name: dir_name,
                    source_path: dir_path.to_string_lossy().to_string(),
                    target_path: None,
                    action: FileAction::TrashDuplicate,
                    reason: format!("DIR_TRASH // {}", rule.name),
                    rule_name: Some(rule.name),
                    file_size: folder_size,
                    hash: None,
                    is_dir: true,
                }),
                RuleAction::MoveTo(dest) => {
                    let target_dir = resolve_target_dir(root_dir, dest);
                    if dir_path.parent() == Some(target_dir.as_path()) || dir_path == &target_dir {
                        return Some(PlannedOperation {
                            id: format!("dir-{idx}"),
                            file_name: dir_name,
                            source_path: dir_path.to_string_lossy().to_string(),
                            target_path: Some(dir_path.to_string_lossy().to_string()),
                            action: FileAction::Skip,
                            reason: "ALREADY_IN_TARGET".to_string(),
                            rule_name: Some(rule.name),
                            file_size: folder_size,
                            hash: None,
                            is_dir: true,
                        });
                    }
                    let dest_path = target_dir.join(&dir_name);
                    Some(PlannedOperation {
                        id: format!("dir-{idx}"),
                        file_name: dir_name,
                        source_path: dir_path.to_string_lossy().to_string(),
                        target_path: Some(dest_path.to_string_lossy().to_string()),
                        action: FileAction::Move,
                        reason: format!("FOLDER // {}", rule.name),
                        rule_name: Some(rule.name),
                        file_size: folder_size,
                        hash: None,
                        is_dir: true,
                    })
                }
            }
        })
        .collect();

    // 2. Scan files
    let candidate_files: Vec<PathBuf> = WalkDir::new(root_dir)
        .max_depth(depth)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_ignored_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| !is_ignored_file(p))
        .collect();

    struct CandidateMatch {
        path: PathBuf,
        file_name: String,
        file_size: u64,
        matched_rule: Option<SortRule>,
        target_dir: Option<PathBuf>,
    }

    let matched: Vec<CandidateMatch> = candidate_files
        .par_iter()
        .filter_map(|path| {
            let meta = fs::metadata(path).ok()?;
            let file_size = meta.len();
            let modified = meta.modified().ok();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();

            let matched_rule = active_rules
                .iter()
                .find(|r| rule_matches_file(r, path, file_size, modified))
                .cloned();

            let target_dir = matched_rule.as_ref().and_then(|r| match &r.action {
                RuleAction::MoveTo(dest) => Some(resolve_target_dir(root_dir, dest)),
                RuleAction::Trash => None,
            });

            Some(CandidateMatch {
                path: path.clone(),
                file_name,
                file_size,
                matched_rule,
                target_dir,
            })
        })
        .collect();

    let mut sizes_by_target: HashMap<PathBuf, HashSet<u64>> = HashMap::new();
    for item in &matched {
        if let Some(ref tdir) = item.target_dir {
            if item.path.parent() != Some(tdir.as_path()) {
                sizes_by_target
                    .entry(tdir.clone())
                    .or_default()
                    .insert(item.file_size);
            }
        }
    }

    let target_hashes_map: HashMap<PathBuf, HashSet<String>> = sizes_by_target
        .par_iter()
        .map(|(dir, sizes)| (dir.clone(), index_target_dir_hashes(dir, sizes)))
        .collect();

    let computed_hashes: Vec<Option<String>> = matched
        .par_iter()
        .map(|item| {
            if item.target_dir.is_some() {
                compute_blake3(&item.path).ok()
            } else {
                None
            }
        })
        .collect();

    let mut seen_batch_hashes: HashMap<PathBuf, HashSet<String>> = HashMap::new();
    let mut operations = Vec::with_capacity(dir_operations.len() + matched.len());
    let mut move_count = 0usize;
    let mut duplicate_count = 0usize;
    let mut skip_count = 0usize;
    let mut total_bytes_to_process = 0u64;

    for op in dir_operations {
        match op.action {
            FileAction::Move => {
                move_count += 1;
                total_bytes_to_process += op.file_size;
            }
            FileAction::TrashDuplicate => {
                duplicate_count += 1;
                total_bytes_to_process += op.file_size;
            }
            FileAction::Skip => {
                skip_count += 1;
            }
        }
        operations.push(op);
    }

    for (idx, item) in matched.into_iter().enumerate() {
        let hash = computed_hashes[idx].clone();
        let op_id = format!("op-{idx}");

        let Some(rule) = item.matched_rule else {
            skip_count += 1;
            operations.push(PlannedOperation {
                id: op_id,
                file_name: item.file_name,
                source_path: item.path.to_string_lossy().to_string(),
                target_path: None,
                action: FileAction::Skip,
                reason: "NO_RULE_MATCH".to_string(),
                rule_name: None,
                file_size: item.file_size,
                hash: None,
                is_dir: false,
            });
            continue;
        };

        match &rule.action {
            RuleAction::Trash => {
                duplicate_count += 1;
                total_bytes_to_process += item.file_size;
                operations.push(PlannedOperation {
                    id: op_id,
                    file_name: item.file_name,
                    source_path: item.path.to_string_lossy().to_string(),
                    target_path: None,
                    action: FileAction::TrashDuplicate,
                    reason: format!("RULE_TRASH: {}", rule.name),
                    rule_name: Some(rule.name),
                    file_size: item.file_size,
                    hash,
                    is_dir: false,
                });
            }
            RuleAction::MoveTo(_) => {
                let target_dir = item.target_dir.unwrap();
                if item.path.parent() == Some(target_dir.as_path()) {
                    skip_count += 1;
                    operations.push(PlannedOperation {
                        id: op_id,
                        file_name: item.file_name,
                        source_path: item.path.to_string_lossy().to_string(),
                        target_path: Some(item.path.to_string_lossy().to_string()),
                        action: FileAction::Skip,
                        reason: "ALREADY_IN_TARGET".to_string(),
                        rule_name: Some(rule.name),
                        file_size: item.file_size,
                        hash,
                        is_dir: false,
                    });
                    continue;
                }

                let is_duplicate = if let Some(ref h) = hash {
                    let exists_in_target = target_hashes_map
                        .get(&target_dir)
                        .map(|set| set.contains(h))
                        .unwrap_or(false);
                    let batch_set = seen_batch_hashes.entry(target_dir.clone()).or_default();
                    let exists_in_batch = !batch_set.insert(h.clone());
                    exists_in_target || exists_in_batch
                } else {
                    false
                };

                if is_duplicate {
                    duplicate_count += 1;
                    total_bytes_to_process += item.file_size;
                    let short_hash = hash
                        .as_deref()
                        .map(|h| &h[..8.min(h.len())])
                        .unwrap_or("unknown");
                    let dest_preview =
                        target_dir.join(&item.file_name).to_string_lossy().to_string();
                    operations.push(PlannedOperation {
                        id: op_id,
                        file_name: item.file_name,
                        source_path: item.path.to_string_lossy().to_string(),
                        target_path: Some(dest_preview),
                        action: FileAction::TrashDuplicate,
                        reason: format!("DUPLICATE // blake3:{short_hash}"),
                        rule_name: Some(rule.name),
                        file_size: item.file_size,
                        hash,
                        is_dir: false,
                    });
                } else {
                    move_count += 1;
                    total_bytes_to_process += item.file_size;
                    let dest_file = target_dir.join(&item.file_name);
                    operations.push(PlannedOperation {
                        id: op_id,
                        file_name: item.file_name,
                        source_path: item.path.to_string_lossy().to_string(),
                        target_path: Some(dest_file.to_string_lossy().to_string()),
                        action: FileAction::Move,
                        reason: format!("RULE // {}", rule.name),
                        rule_name: Some(rule.name),
                        file_size: item.file_size,
                        hash,
                        is_dir: false,
                    });
                }
            }
        }
    }

    Ok(SortPlan {
        root_dir: root_dir.to_string_lossy().to_string(),
        scanned_at: Utc::now().to_rfc3339(),
        total_files: operations.len(),
        move_count,
        duplicate_count,
        skip_count,
        total_bytes_to_process,
        operations,
    })
}
