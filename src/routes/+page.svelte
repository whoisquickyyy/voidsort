<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import RulesModal from "$lib/RulesModal.svelte";
  import { basename, formatBytes, formatTimeShort, relativeToRoot } from "$lib/format";
  import { i18n, t, toggleLocale } from "$lib/i18n.svelte";
  import type {
    AppStats,
    ExecutionResult,
    SortPlan,
    SortProgressEvent,
    SortRule,
    UndoResult,
    WatchedFolder,
  } from "$lib/types";

  let rules = $state<SortRule[]>([]);
  let watchedFolders = $state<WatchedFolder[]>([]);
  let stats = $state<AppStats>({
    totalSortedFiles: 0,
    totalBytesOrganized: 0,
    totalDuplicatesRemoved: 0,
    lastSessionId: null,
    canUndo: false,
    recentHistory: [],
  });

  let selectedDir = $state<string | null>(null);
  let scanDepth = $state<number>(1);
  let plan = $state<SortPlan | null>(null);
  let filterMode = $state<"ALL" | "MOVE" | "DUP" | "SKIP">("ALL");

  let isDragging = $state(false);
  let isScanning = $state(false);
  let isExecuting = $state(false);
  let isUndoing = $state(false);
  let rulesOpen = $state(false);
  let logExpanded = $state(false);

  let progress = $state<SortProgressEvent | null>(null);
  let statusBanner = $state<{ text: string; tone: "neutral" | "warn" } | null>(null);

  // GitHub Auto-Updater state
  let checkingUpdate = $state(false);
  let installingUpdate = $state(false);
  let availableUpdate = $state<Update | null>(null);

  let activeWatchCount = $derived(watchedFolders.filter((f) => f.enabled).length);

  let filteredOperations = $derived.by(() => {
    if (!plan) return [];
    if (filterMode === "ALL") return plan.operations;
    if (filterMode === "MOVE") return plan.operations.filter((o) => o.action === "Move");
    if (filterMode === "DUP") return plan.operations.filter((o) => o.action === "TrashDuplicate");
    return plan.operations.filter((o) => o.action === "Skip");
  });

  let actionableCount = $derived(
    plan ? plan.moveCount + plan.duplicateCount : 0
  );

  function showBanner(text: string, tone: "neutral" | "warn" = "neutral") {
    statusBanner = { text, tone };
    setTimeout(() => {
      if (statusBanner?.text === text) {
        statusBanner = null;
      }
    }, 5000);
  }

  async function refreshMetadata() {
    if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
      rules = [
        {
          id: "preset-folder-projects",
          name: "Folder: Creative & DAW Projects",
          enabled: true,
          priority: 5,
          conditions: { extensions: [], nameContains: null, minSizeBytes: null, maxSizeBytes: null, minAgeDays: null, targetKind: "Folders", folderContainsExt: ["aep", "flp", "prproj", "psd"] },
          action: { type: "MoveTo", target: "Projects/Creative_&_DAW" },
        },
        {
          id: "preset-folder-apps",
          name: "Folder: Unpacked Apps & Tools",
          enabled: true,
          priority: 8,
          conditions: { extensions: [], nameContains: null, minSizeBytes: null, maxSizeBytes: null, minAgeDays: null, targetKind: "Folders", folderContainsExt: ["exe", "msi", "dll"] },
          action: { type: "MoveTo", target: "Apps_&_Tools" },
        },
        {
          id: "preset-torrents",
          name: "Torrents",
          enabled: true,
          priority: 15,
          conditions: { extensions: ["torrent"], nameContains: null, minSizeBytes: null, maxSizeBytes: null, minAgeDays: null, targetKind: "Files", folderContainsExt: [] },
          action: { type: "MoveTo", target: "Torrents" },
        },
        {
          id: "preset-adobe-fx",
          name: "Adobe & Video FX",
          enabled: true,
          priority: 18,
          conditions: { extensions: ["aep", "ffx", "prfpset", "cube", "psd"], nameContains: null, minSizeBytes: null, maxSizeBytes: null, minAgeDays: null, targetKind: "Files", folderContainsExt: [] },
          action: { type: "MoveTo", target: "Creative/Adobe_&_FX" },
        },
        {
          id: "preset-daw-midi",
          name: "DAW & MIDI",
          enabled: true,
          priority: 25,
          conditions: { extensions: ["mid", "flp", "fst", "als"], nameContains: null, minSizeBytes: null, maxSizeBytes: null, minAgeDays: null, targetKind: "Files", folderContainsExt: [] },
          action: { type: "MoveTo", target: "Audio/DAW_&_MIDI" },
        },
      ];
      watchedFolders = [
        { id: 1, path: "C:\\Users\\User\\Downloads", enabled: true, isDefault: true },
        { id: 2, path: "C:\\Users\\User\\Desktop", enabled: false, isDefault: false },
      ];
      stats = {
        totalSortedFiles: 1428,
        totalBytesOrganized: 18_420_000_000,
        totalDuplicatesRemoved: 94,
        lastSessionId: "demo-session",
        canUndo: true,
        recentHistory: [
          { id: 1, sessionId: "demo", oldPath: "C:\\Downloads\\сигареты.aep", newPath: "C:\\Downloads\\Creative\\Adobe_&_FX\\сигареты.aep", actionType: "MOVE", fileSize: 42_500_000, timestamp: new Date().toISOString() },
          { id: 2, sessionId: "demo", oldPath: "C:\\Downloads\\Aseprite-v1.3.18.1-Windows", newPath: "C:\\Downloads\\Apps_&_Tools\\Aseprite-v1.3.18.1-Windows", actionType: "MOVE_DIR", fileSize: 128_000_000, timestamp: new Date().toISOString() },
        ],
      };
      selectedDir = "C:\\Users\\User\\Downloads";
      plan = {
        rootDir: "C:\\Users\\User\\Downloads",
        scannedAt: new Date().toISOString(),
        totalFiles: 7,
        moveCount: 5,
        duplicateCount: 1,
        skipCount: 1,
        totalBytesToProcess: 284_500_000,
        operations: [
          { id: "d1", fileName: "Aseprite-v1.3.18.1-Windows", sourcePath: "C:\\Users\\User\\Downloads\\Aseprite-v1.3.18.1-Windows", targetPath: "C:\\Users\\User\\Downloads\\Apps_&_Tools\\Aseprite-v1.3.18.1-Windows", action: "Move", reason: "FOLDER // Unpacked Apps & Tools", ruleName: "Folder: Unpacked Apps & Tools", fileSize: 128_400_000, hash: null, isDir: true },
          { id: "d2", fileName: "темыч лучший (проект из ТТ)", sourcePath: "C:\\Users\\User\\Downloads\\темыч лучший (проект из ТТ)", targetPath: "C:\\Users\\User\\Downloads\\Projects\\Creative_&_DAW\\темыч лучший (проект из ТТ)", action: "Move", reason: "FOLDER // Creative & DAW Projects", ruleName: "Folder: Creative & DAW Projects", fileSize: 94_200_000, hash: null, isDir: true },
          { id: "f1", fileName: "сигареты.aep", sourcePath: "C:\\Users\\User\\Downloads\\сигареты.aep", targetPath: "C:\\Users\\User\\Downloads\\Creative\\Adobe_&_FX\\сигареты.aep", action: "Move", reason: "RULE // Adobe & Video FX", ruleName: "Adobe & Video FX", fileSize: 42_500_000, hash: null, isDir: false },
          { id: "f2", fileName: "Macbook Window PopUp Animation.ffx", sourcePath: "C:\\Users\\User\\Downloads\\Macbook Window PopUp Animation.ffx", targetPath: "C:\\Users\\User\\Downloads\\Creative\\Adobe_&_FX\\Macbook Window PopUp Animation.ffx", action: "Move", reason: "RULE // Adobe & Video FX", ruleName: "Adobe & Video FX", fileSize: 1_840_000, hash: null, isDir: false },
          { id: "f3", fileName: "Image-Line_FL_Studio_26.torrent", sourcePath: "C:\\Users\\User\\Downloads\\Image-Line_FL_Studio_26.torrent", targetPath: "C:\\Users\\User\\Downloads\\Torrents\\Image-Line_FL_Studio_26.torrent", action: "Move", reason: "RULE // Torrents", ruleName: "Torrents", fileSize: 184_000, hash: null, isDir: false },
          { id: "f4", fileName: "Melancholy Piano (1).mid", sourcePath: "C:\\Users\\User\\Downloads\\Melancholy Piano (1).mid", targetPath: "C:\\Users\\User\\Downloads\\Audio\\DAW_&_MIDI\\Melancholy Piano (1).mid", action: "TrashDuplicate", reason: "DUPLICATE // blake3:8f4a21c9", ruleName: "DAW & MIDI", fileSize: 42_000, hash: "8f4a21c9", isDir: false },
          { id: "f5", fileName: "MachineID.dat", sourcePath: "C:\\Users\\User\\Downloads\\MachineID.dat", targetPath: null, action: "Skip", reason: "NO_RULE_MATCH", ruleName: null, fileSize: 1_024, hash: null, isDir: false },
        ],
      };
      if (window.location.search.includes("rules=1")) {
        rulesOpen = true;
      }
      return;
    }

    const [loadedRules, loadedWatch, loadedStats] = await Promise.all([
      invoke<SortRule[]>("get_rules"),
      invoke<WatchedFolder[]>("get_watched_folders"),
      invoke<AppStats>("get_stats"),
    ]);
    rules = loadedRules;
    watchedFolders = loadedWatch;
    stats = loadedStats;
  }

  async function runScan(dirPath: string) {
    selectedDir = dirPath;
    isScanning = true;
    try {
      plan = await invoke<SortPlan>("scan_directory", {
        path: dirPath,
        maxDepth: scanDepth,
      });
    } catch (err) {
      showBanner(`SCAN_ERR: ${String(err)}`, "warn");
    } finally {
      isScanning = false;
    }
  }

  async function pickTargetDirectory() {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: t("dropTitle"),
    });
    if (typeof selected === "string") {
      await runScan(selected);
    }
  }

  async function addWatchedFolder() {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: t("watchlistTitle"),
    });
    if (typeof selected === "string") {
      watchedFolders = await invoke<WatchedFolder[]>("toggle_watch_folder", {
        path: selected,
        enabled: true,
      });
      showBanner(`WATCH_ADDED: ${basename(selected)}`);
    }
  }

  async function toggleWatch(folder: WatchedFolder) {
    watchedFolders = await invoke<WatchedFolder[]>("toggle_watch_folder", {
      path: folder.path,
      enabled: !folder.enabled,
    });
  }

  async function removeWatch(folder: WatchedFolder) {
    watchedFolders = await invoke<WatchedFolder[]>("remove_watch_folder", {
      path: folder.path,
    });
  }

  async function handleExecutePlan() {
    if (!plan || actionableCount === 0 || isExecuting) return;
    isExecuting = true;
    progress = {
      sessionId: "",
      current: 0,
      total: actionableCount,
      currentFile: "...",
      status: "STARTING",
    };

    try {
      const result = await invoke<ExecutionResult>("execute_plan", { plan });
      await refreshMetadata();
      if (selectedDir) {
        await runScan(selectedDir);
      }
      if (result.errors.length > 0) {
        showBanner(
          `DONE: ${result.moved} MOVE, ${result.trashedDuplicates} DUP (${result.errors.length} ERR)`,
          "warn"
        );
      } else {
        showBanner(
          `DONE: ${result.moved} MOVE // ${result.trashedDuplicates} DUP_TRASH`
        );
      }
    } catch (err) {
      showBanner(`EXEC_ERR: ${String(err)}`, "warn");
    } finally {
      isExecuting = false;
      progress = null;
    }
  }

  async function handleUndo() {
    if (!stats.canUndo || isUndoing) return;
    isUndoing = true;
    try {
      const res = await invoke<UndoResult>("undo_last");
      await refreshMetadata();
      if (selectedDir) {
        await runScan(selectedDir);
      }
      showBanner(
        `UNDO: ${res.restored} RESTORED` +
          (res.errors.length ? ` (${res.errors.length} NOTES)` : ""),
        res.errors.length ? "warn" : "neutral"
      );
    } catch (err) {
      showBanner(`UNDO_ERR: ${String(err)}`, "warn");
    } finally {
      isUndoing = false;
    }
  }

  async function handleSaveRule(rule: SortRule) {
    rules = await invoke<SortRule[]>("save_rule", { rule });
    if (selectedDir) {
      await runScan(selectedDir);
    }
  }

  async function handleDeleteRule(id: string) {
    rules = await invoke<SortRule[]>("delete_rule", { id });
    if (selectedDir) {
      await runScan(selectedDir);
    }
  }

  async function checkForUpdates(silent = false) {
    if (checkingUpdate) return;
    checkingUpdate = true;
    try {
      const update = await check();
      if (update) {
        availableUpdate = update;
      } else if (!silent) {
        showBanner(t("upToDate"));
      }
    } catch (err) {
      if (!silent) {
        showBanner(`${t("updateErr")}: ${String(err)}`, "warn");
      }
    } finally {
      checkingUpdate = false;
    }
  }

  async function installUpdate() {
    if (!availableUpdate || installingUpdate) return;
    installingUpdate = true;
    try {
      await availableUpdate.downloadAndInstall();
      await relaunch();
    } catch (err) {
      showBanner(`${t("updateErr")}: ${String(err)}`, "warn");
      installingUpdate = false;
    }
  }

  async function winMinimize() {
    await getCurrentWindow().minimize();
  }

  async function winToggleMaximize() {
    await getCurrentWindow().toggleMaximize();
  }

  async function winCloseToTray() {
    await getCurrentWindow().hide();
  }

  onMount(() => {
    let unlistenDrag: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;
    let unlistenWatcher: (() => void) | undefined;

    (async () => {
      await refreshMetadata();
      if (!("__TAURI_INTERNALS__" in window)) {
        return;
      }

      const defaultDl = watchedFolders.find((f) => f.isDefault);
      if (defaultDl) {
        await runScan(defaultDl.path);
      }

      // Silent startup check for GitHub releases
      void checkForUpdates(true);

      unlistenDrag = await getCurrentWebview().onDragDropEvent(async (event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          isDragging = true;
        } else if (event.payload.type === "leave") {
          isDragging = false;
        } else if (event.payload.type === "drop") {
          isDragging = false;
          const droppedPath = event.payload.paths?.[0];
          if (droppedPath) {
            await runScan(droppedPath);
          }
        }
      });

      unlistenProgress = await listen<SortProgressEvent>("sort-progress", (e) => {
        progress = e.payload;
      });

      unlistenWatcher = await listen<ExecutionResult>("watcher-sorted", async (e) => {
        await refreshMetadata();
        showBanner(
          `DAEMON_AUTO: ${e.payload.moved} MOVE // ${e.payload.trashedDuplicates} DUP_TRASH`
        );
        if (selectedDir) {
          await runScan(selectedDir);
        }
      });
    })();

    const handleKeydown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && rulesOpen) {
        rulesOpen = false;
      }
    };
    window.addEventListener("keydown", handleKeydown);

    return () => {
      unlistenDrag?.();
      unlistenProgress?.();
      unlistenWatcher?.();
      window.removeEventListener("keydown", handleKeydown);
    };
  });
</script>

<div class="flex h-screen w-screen flex-col border border-[#222226] bg-[#09090B] text-[#EDEDEF] select-none">
  <!-- Custom 32px Industrial Titlebar -->
  <header
    data-tauri-drag-region
    class="flex h-8 shrink-0 items-center justify-between border-b border-[#222226] bg-[#111114] px-3"
  >
    <div data-tauri-drag-region class="flex items-center gap-2 pointer-events-none">
      <!-- Inline VoidSort Logo Mark -->
      <svg class="h-4 w-4 shrink-0" viewBox="0 0 1024 1024" aria-hidden="true">
        <rect x="32" y="32" width="960" height="960" rx="120" fill="#09090B" stroke="#2E2E34" stroke-width="24"/>
        <polygon points="248,320 360,320 512,720 664,320 776,320 562,824 462,824" fill="#FFFFFF"/>
        <rect x="692" y="692" width="110" height="110" fill="#9E4756"/>
      </svg>
      <div
        class="h-1.5 w-1.5 rounded-[1px] {isExecuting
          ? 'bg-white animate-pulse'
          : activeWatchCount > 0
            ? 'bg-white'
            : 'bg-[#6E6E77]'}"
      ></div>
      <span class="font-mono text-[11px] font-semibold tracking-wider text-white">
        VOIDSORT // {isExecuting
          ? t("executingPlan")
          : activeWatchCount > 0
            ? `${t("daemonActive")} (${activeWatchCount})`
            : t("daemonReady")}
      </span>
    </div>

    <div class="flex items-center gap-1.5">
      <button
        type="button"
        onclick={toggleLocale}
        class="border border-[#222226] bg-[#09090B] px-2 py-0.5 font-mono text-[10px] text-[#6E6E77] hover:border-white hover:text-white rounded-[2px] cursor-pointer"
        title="RU / EN"
      >
        {i18n.locale.toUpperCase()}
      </button>

      <button
        type="button"
        onclick={() => checkForUpdates(false)}
        disabled={checkingUpdate}
        class="border border-[#222226] bg-[#09090B] px-2 py-0.5 font-mono text-[10px] text-[#EDEDEF] hover:border-white hover:text-white disabled:opacity-40 rounded-[2px] cursor-pointer"
      >
        {checkingUpdate ? t("checkingUpdateBtn") : t("checkUpdateBtn")}
      </button>

      <button
        type="button"
        onclick={() => (rulesOpen = true)}
        class="border border-[#222226] bg-[#09090B] px-2.5 py-0.5 font-mono text-[11px] text-[#EDEDEF] hover:border-white hover:text-white rounded-[2px] cursor-pointer"
      >
        {t("rulesBtn")}
      </button>

      <button
        type="button"
        onclick={handleUndo}
        disabled={!stats.canUndo || isUndoing}
        class="border border-[#222226] bg-[#09090B] px-2.5 py-0.5 font-mono text-[11px] text-[#EDEDEF] hover:border-white hover:text-white disabled:opacity-30 disabled:hover:border-[#222226] rounded-[2px] cursor-pointer"
      >
        {isUndoing ? t("undoingBtn") : t("undoBtn")}
      </button>

      <div class="mx-1 h-3.5 w-[1px] bg-[#222226]"></div>

      <button
        type="button"
        onclick={winMinimize}
        title={t("minimize")}
        class="flex h-5 w-6 items-center justify-center font-mono text-xs text-[#6E6E77] hover:bg-[#222226] hover:text-white rounded-[2px] cursor-pointer"
      >
        _
      </button>
      <button
        type="button"
        onclick={winToggleMaximize}
        title={t("maximize")}
        class="flex h-5 w-6 items-center justify-center font-mono text-[11px] text-[#6E6E77] hover:bg-[#222226] hover:text-white rounded-[2px] cursor-pointer"
      >
        □
      </button>
      <button
        type="button"
        onclick={winCloseToTray}
        title={t("hideToTray")}
        class="flex h-5 w-6 items-center justify-center font-mono text-xs text-[#6E6E77] hover:bg-[#9E4756] hover:text-white rounded-[2px] cursor-pointer"
      >
        ×
      </button>
    </div>
  </header>

  {#if availableUpdate}
    <div class="flex items-center justify-between border-b border-white/30 bg-[#111114] px-4 py-1.5 font-mono text-[11px]">
      <span class="text-white">
        {t("updateAvailable")}: <span class="font-semibold">v{availableUpdate.version}</span>
      </span>
      <div class="flex items-center gap-2">
        <button
          type="button"
          onclick={installUpdate}
          disabled={installingUpdate}
          class="bg-white px-2.5 py-0.5 text-[10px] font-semibold text-[#09090B] hover:bg-[#EDEDEF] rounded-[2px] cursor-pointer"
        >
          {installingUpdate ? t("installingUpdate") : t("installRestart")}
        </button>
        <button
          type="button"
          onclick={() => (availableUpdate = null)}
          class="text-[#6E6E77] hover:text-white cursor-pointer"
        >
          ×
        </button>
      </div>
    </div>
  {/if}

  <!-- Main Split-View -->
  <div class="flex min-h-0 flex-1">
    <!-- Left Column (320px) -->
    <aside class="flex w-[320px] shrink-0 flex-col border-r border-[#222226] bg-[#111114]">
      <!-- Drag-and-Drop Target Zone -->
      <div class="border-b border-[#222226] p-3">
        <button
          type="button"
          onclick={pickTargetDirectory}
          class="flex w-full flex-col items-center justify-center gap-2 border border-dashed p-5 text-center transition-colors rounded-[2px] cursor-pointer {isDragging
            ? 'border-white bg-white/5'
            : 'border-[#2E2E34] bg-[#09090B] hover:border-[#6E6E77]'}"
        >
          <span class="font-mono text-xs font-semibold tracking-wider text-white">
            {t("dropTitle")}
          </span>
          <span class="font-mono text-[10px] text-[#6E6E77]">
            {t("dropHint")}
          </span>
        </button>

        {#if selectedDir}
          <div class="mt-2.5 flex items-center justify-between gap-2 border border-[#222226] bg-[#09090B] px-2.5 py-1.5 rounded-[2px]">
            <div class="min-w-0">
              <div class="font-mono text-[9px] uppercase text-[#6E6E77]">{t("activeTarget")}</div>
              <div class="truncate font-mono text-[11px] text-[#EDEDEF]" title={selectedDir}>
                {selectedDir}
              </div>
            </div>
            <button
              type="button"
              onclick={() => selectedDir && runScan(selectedDir)}
              disabled={isScanning}
              class="shrink-0 border border-[#222226] px-2 py-1 font-mono text-[10px] text-[#EDEDEF] hover:border-white rounded-[2px] cursor-pointer"
            >
              {isScanning ? "..." : t("rescan")}
            </button>
          </div>
        {/if}

        <div class="mt-2 flex items-center justify-between font-mono text-[10px] text-[#6E6E77]">
          <span>{t("scanDepth")}</span>
          <div class="flex gap-1">
            <button
              type="button"
              onclick={() => {
                scanDepth = 1;
                if (selectedDir) runScan(selectedDir);
              }}
              class="border px-2 py-0.5 rounded-[2px] cursor-pointer {scanDepth === 1
                ? 'border-white bg-white text-[#09090B] font-semibold'
                : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
            >
              {t("topLevel")}
            </button>
            <button
              type="button"
              onclick={() => {
                scanDepth = 3;
                if (selectedDir) runScan(selectedDir);
              }}
              class="border px-2 py-0.5 rounded-[2px] cursor-pointer {scanDepth === 3
                ? 'border-white bg-white text-[#09090B] font-semibold'
                : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
            >
              {t("deep3")}
            </button>
          </div>
        </div>
      </div>

      <!-- Watchlist -->
      <div class="flex min-h-0 flex-1 flex-col p-3">
        <div class="mb-2 flex items-center justify-between">
          <span class="font-mono text-[11px] font-semibold tracking-wider text-[#6E6E77]">
            {t("watchlistTitle")}
          </span>
          <button
            type="button"
            onclick={addWatchedFolder}
            class="border border-[#222226] bg-[#09090B] px-2 py-0.5 font-mono text-[10px] text-[#EDEDEF] hover:border-white rounded-[2px] cursor-pointer"
          >
            {t("addWatch")}
          </button>
        </div>

        <div class="flex-1 space-y-1.5 overflow-y-auto">
          {#each watchedFolders as folder (folder.path)}
            <div
              class="flex items-center justify-between gap-2 border border-[#222226] bg-[#09090B] p-2 rounded-[2px]"
            >
              <button
                type="button"
                onclick={() => runScan(folder.path)}
                class="min-w-0 flex-1 text-left cursor-pointer group"
                title={folder.path}
              >
                <div class="flex items-center gap-1.5">
                  <span class="truncate font-mono text-xs text-[#EDEDEF] group-hover:text-white">
                    {basename(folder.path)}
                  </span>
                  {#if folder.isDefault}
                    <span class="border border-[#222226] px-1 font-mono text-[9px] text-[#6E6E77] rounded-[2px]">
                      {t("defaultTag")}
                    </span>
                  {/if}
                </div>
                <div class="truncate font-mono text-[10px] text-[#6E6E77]">
                  {folder.path}
                </div>
              </button>

              <div class="flex shrink-0 items-center gap-1">
                <button
                  type="button"
                  onclick={() => toggleWatch(folder)}
                  class="w-11 border py-0.5 font-mono text-[10px] rounded-[2px] cursor-pointer {folder.enabled
                    ? 'border-white bg-white text-[#09090B] font-semibold'
                    : 'border-[#222226] bg-[#111114] text-[#6E6E77]'}"
                >
                  {folder.enabled ? t("on") : t("off")}
                </button>
                {#if !folder.isDefault}
                  <button
                    type="button"
                    onclick={() => removeWatch(folder)}
                    class="border border-[#222226] px-1.5 py-0.5 font-mono text-[10px] text-[#6E6E77] hover:border-[#9E4756] hover:text-[#9E4756] rounded-[2px] cursor-pointer"
                    title={t("removeWatchTitle")}
                  >
                    ×
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      </div>

      <!-- Telemetry Footer -->
      <div class="border-t border-[#222226] bg-[#09090B] p-3 font-mono text-[10px]">
        <div class="mb-1.5 text-[#6E6E77]">{t("telemetryTitle")}</div>
        <div class="grid grid-cols-3 gap-1.5">
          <div class="border border-[#222226] bg-[#111114] p-1.5 rounded-[2px]">
            <div class="text-[#6E6E77] truncate">{t("sorted")}</div>
            <div class="text-xs font-semibold text-white">{stats.totalSortedFiles}</div>
          </div>
          <div class="border border-[#222226] bg-[#111114] p-1.5 rounded-[2px]">
            <div class="text-[#6E6E77] truncate">{t("volume")}</div>
            <div class="text-xs font-semibold text-white">{formatBytes(stats.totalBytesOrganized)}</div>
          </div>
          <div class="border border-[#222226] bg-[#111114] p-1.5 rounded-[2px]">
            <div class="text-[#6E6E77] truncate">{t("dupDel")}</div>
            <div class="text-xs font-semibold text-[#9E4756]">{stats.totalDuplicatesRemoved}</div>
          </div>
        </div>
      </div>
    </aside>

    <!-- Right Column: Dry-Run Preview & Execution -->
    <main class="flex min-w-0 flex-1 flex-col bg-[#09090B]">
      <!-- Preview Header -->
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#222226] bg-[#111114] px-4 py-2.5">
        <div class="flex items-center gap-3">
          <span class="font-mono text-xs font-semibold tracking-wider text-white">
            {t("previewTitle")}
          </span>
          {#if plan}
            <div class="flex items-center gap-2 font-mono text-[11px]">
              <span class="border border-[#222226] bg-[#09090B] px-2 py-0.5 text-[#EDEDEF] rounded-[2px]">
                {t("moveLabel")}: {plan.moveCount}
              </span>
              <span class="border border-[#9E4756]/60 bg-[#9E4756]/15 px-2 py-0.5 text-[#EDEDEF] rounded-[2px]">
                {t("dupLabel")}: {plan.duplicateCount}
              </span>
              <span class="border border-[#222226] bg-[#09090B] px-2 py-0.5 text-[#6E6E77] rounded-[2px]">
                {t("skipLabel")}: {plan.skipCount}
              </span>
              <span class="text-[#6E6E77]">
                {formatBytes(plan.totalBytesToProcess)}
              </span>
            </div>
          {/if}
        </div>

        <!-- Filter Tabs -->
        <div class="flex items-center gap-1 font-mono text-[10px]">
          {#each [["ALL", t("filterAll")], ["MOVE", t("filterMove")], ["DUP", t("filterDup")], ["SKIP", t("filterSkip")]] as [key, label]}
            <button
              type="button"
              onclick={() => (filterMode = key as typeof filterMode)}
              class="border px-2 py-1 rounded-[2px] cursor-pointer {filterMode === key
                ? 'border-white bg-white text-[#09090B] font-semibold'
                : 'border-[#222226] bg-[#09090B] text-[#6E6E77] hover:text-[#EDEDEF]'}"
            >
              {label}
            </button>
          {/each}
        </div>
      </div>

      {#if statusBanner}
        <div
          class="border-b px-4 py-1.5 font-mono text-[11px] {statusBanner.tone === 'warn'
            ? 'border-[#9E4756] bg-[#9E4756]/15 text-[#EDEDEF]'
            : 'border-[#222226] bg-[#111114] text-white'}"
        >
          {statusBanner.text}
        </div>
      {/if}

      <!-- Operations Table -->
      <div class="min-h-0 flex-1 overflow-auto">
        {#if isScanning}
          <div class="flex h-full items-center justify-center font-mono text-xs text-[#6E6E77]">
            {t("scanningFs")}
          </div>
        {:else if !plan}
          <div class="flex h-full flex-col items-center justify-center gap-2 text-center">
            <div class="font-mono text-xs text-[#6E6E77]">{t("noDirSelected")}</div>
            <div class="font-mono text-[11px] text-[#6E6E77]">
              {t("noDirHint")}
            </div>
          </div>
        {:else if filteredOperations.length === 0}
          <div class="flex h-full items-center justify-center font-mono text-xs text-[#6E6E77]">
            {t("emptyView")}
          </div>
        {:else}
          <table class="w-full border-collapse text-left font-mono text-[11px]">
            <thead class="sticky top-0 z-10 border-b border-[#222226] bg-[#111114] text-[10px] text-[#6E6E77]">
              <tr>
                <th class="px-3 py-2 font-medium w-28">{t("colAction")}</th>
                <th class="px-3 py-2 font-medium">{t("colSource")}</th>
                <th class="px-2 py-2 font-medium w-6">-&gt;</th>
                <th class="px-3 py-2 font-medium">{t("colTarget")}</th>
                <th class="px-3 py-2 font-medium text-right w-24">{t("colSize")}</th>
                <th class="px-3 py-2 font-medium w-48">{t("colReason")}</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[#222226]/60">
              {#each filteredOperations as op (op.id)}
                <tr
                  class="hover:bg-[#111114]/80 {op.action === 'TrashDuplicate'
                    ? 'bg-[#9E4756]/10'
                    : op.action === 'Skip'
                      ? 'opacity-45'
                      : ''}"
                >
                  <td class="px-3 py-1.5">
                    {#if op.action === "Move"}
                      <span class="inline-block border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[10px] text-white rounded-[2px]">
                        {t("tagMove")}
                      </span>
                    {:else if op.action === "TrashDuplicate"}
                      <span class="inline-block border border-[#9E4756] bg-[#9E4756]/25 px-1.5 py-0.5 text-[10px] text-white rounded-[2px]">
                        {t("tagDupTrash")}
                      </span>
                    {:else}
                      <span class="inline-block border border-[#222226] px-1.5 py-0.5 text-[10px] text-[#6E6E77] rounded-[2px]">
                        {t("tagSkip")}
                      </span>
                    {/if}
                  </td>
                  <td class="max-w-[220px] truncate px-3 py-1.5 text-[#EDEDEF]" title={op.sourcePath}>
                    {#if op.isDir}
                      <span class="mr-1.5 border border-[#2E2E34] bg-[#111114] px-1 py-0.5 text-[9px] text-[#6E6E77] rounded-[2px]">
                        {t("dirBadge")}
                      </span>
                    {/if}
                    {op.fileName}
                  </td>
                  <td class="px-2 py-1.5 text-[#6E6E77]">-&gt;</td>
                  <td class="max-w-[260px] truncate px-3 py-1.5 text-[#EDEDEF]" title={op.targetPath ?? "TRASH"}>
                    {#if op.action === "TrashDuplicate"}
                      <span class="text-[#9E4756]">{t("osTrash")}</span>
                    {:else if op.targetPath && plan}
                      {relativeToRoot(op.targetPath, plan.rootDir)}
                    {:else}
                      <span class="text-[#6E6E77]">—</span>
                    {/if}
                  </td>
                  <td class="px-3 py-1.5 text-right text-[#6E6E77]">
                    {formatBytes(op.fileSize)}
                  </td>
                  <td class="max-w-[200px] truncate px-3 py-1.5 text-[10px] text-[#6E6E77]" title={op.reason}>
                    {op.reason}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </div>

      <!-- Recent Operation Log (Collapsible) -->
      <div class="border-t border-[#222226] bg-[#111114]">
        <button
          type="button"
          onclick={() => (logExpanded = !logExpanded)}
          class="flex w-full items-center justify-between px-4 py-1.5 font-mono text-[10px] text-[#6E6E77] hover:text-[#EDEDEF] cursor-pointer"
        >
          <span>{t("opLog")} ({stats.recentHistory.length} {t("recent")})</span>
          <span>{logExpanded ? t("hide") : t("show")}</span>
        </button>

        {#if logExpanded}
          <div class="max-h-36 overflow-y-auto border-t border-[#222226] bg-[#09090B] px-4 py-2 font-mono text-[10px] space-y-1">
            {#if stats.recentHistory.length === 0}
              <div class="text-[#6E6E77]">{t("noOpsRecorded")}</div>
            {:else}
              {#each stats.recentHistory as rec (rec.id)}
                <div class="flex items-center justify-between gap-3 text-[#6E6E77]">
                  <span class="shrink-0">[{formatTimeShort(rec.timestamp)}]</span>
                  <span
                    class="shrink-0 {rec.actionType === 'TRASH_DUPLICATE'
                      ? 'text-[#9E4756]'
                      : 'text-white'}"
                  >
                    {rec.actionType}
                  </span>
                  <span class="min-w-0 flex-1 truncate text-[#EDEDEF]">
                    {basename(rec.oldPath)} -&gt; {rec.newPath === "TRASH" ? t("osTrash") : basename(rec.newPath)}
                  </span>
                  <span class="shrink-0">{formatBytes(rec.fileSize)}</span>
                </div>
              {/each}
            {/if}
          </div>
        {/if}
      </div>

      <!-- Bottom Execution Bar -->
      <div class="border-t border-[#222226] bg-[#111114] px-4 py-3">
        {#if progress}
          <div class="mb-2.5 space-y-1 font-mono text-[10px]">
            <div class="flex justify-between text-[#EDEDEF]">
              <span>{progress.status}: {progress.currentFile}</span>
              <span>{progress.current} / {progress.total}</span>
            </div>
            <div class="h-1 w-full bg-[#222226]">
              <div
                class="h-full bg-white transition-all duration-150"
                style="width: {progress.total > 0 ? (progress.current / progress.total) * 100 : 0}%"
              ></div>
            </div>
          </div>
        {/if}

        <div class="flex items-center justify-between gap-4">
          <div class="font-mono text-[11px] text-[#6E6E77]">
            {#if plan}
              {t("readyPrefix")} <span class="text-[#EDEDEF]">{actionableCount}</span> {t("actionsQueued")}
              ({formatBytes(plan.totalBytesToProcess)})
            {:else}
              {t("awaitingScan")}
            {/if}
          </div>

          <button
            type="button"
            onclick={handleExecutePlan}
            disabled={!plan || actionableCount === 0 || isExecuting || isScanning}
            class="bg-white px-6 py-2 font-mono text-xs font-semibold tracking-wider text-[#09090B] hover:bg-[#EDEDEF] disabled:opacity-25 rounded-[2px] cursor-pointer"
          >
            {isExecuting ? t("executing") : t("executePlan")}
          </button>
        </div>
      </div>
    </main>
  </div>
</div>

<RulesModal
  open={rulesOpen}
  {rules}
  onClose={() => (rulesOpen = false)}
  onSaveRule={handleSaveRule}
  onDeleteRule={handleDeleteRule}
/>
