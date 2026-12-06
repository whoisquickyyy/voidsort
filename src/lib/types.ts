export type TargetKind = "Files" | "Folders" | "Both";

export interface RuleConditions {
  extensions: string[];
  nameContains: string | null;
  minSizeBytes: number | null;
  maxSizeBytes: number | null;
  minAgeDays: number | null;
  targetKind?: TargetKind;
  folderContainsExt?: string[];
}

export type RuleAction =
  | { type: "MoveTo"; target: string }
  | { type: "Trash" };

export interface SortRule {
  id: string;
  name: string;
  enabled: boolean;
  priority: number;
  conditions: RuleConditions;
  action: RuleAction;
}

export type FileAction = "Move" | "TrashDuplicate" | "Skip";

export interface PlannedOperation {
  id: string;
  fileName: string;
  sourcePath: string;
  targetPath: string | null;
  action: FileAction;
  reason: string;
  ruleName: string | null;
  fileSize: number;
  hash: string | null;
  isDir?: boolean;
}

export interface SortPlan {
  rootDir: string;
  scannedAt: string;
  totalFiles: number;
  moveCount: number;
  duplicateCount: number;
  skipCount: number;
  totalBytesToProcess: number;
  operations: PlannedOperation[];
}

export interface HistoryRecord {
  id: number;
  sessionId: string;
  oldPath: string;
  newPath: string;
  actionType: string;
  fileSize: number;
  timestamp: string;
}

export interface WatchedFolder {
  id: number;
  path: string;
  enabled: boolean;
  isDefault: boolean;
}

export interface SortProgressEvent {
  sessionId: string;
  current: number;
  total: number;
  currentFile: string;
  status: string;
}

export interface AppStats {
  totalSortedFiles: number;
  totalBytesOrganized: number;
  totalDuplicatesRemoved: number;
  lastSessionId: string | null;
  canUndo: boolean;
  recentHistory: HistoryRecord[];
}

export interface ExecutionResult {
  sessionId: string;
  moved: number;
  trashedDuplicates: number;
  errors: string[];
}

export interface UndoResult {
  sessionId: string;
  restored: number;
  errors: string[];
}
