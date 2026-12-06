<script lang="ts">
  import type { SortRule, RuleAction, TargetKind } from "./types";
  import { formatBytes } from "./format";
  import { t } from "./i18n.svelte";

  interface Props {
    open: boolean;
    rules: SortRule[];
    onClose: () => void;
    onSaveRule: (rule: SortRule) => Promise<void>;
    onDeleteRule: (id: string) => Promise<void>;
  }

  let { open, rules, onClose, onSaveRule, onDeleteRule }: Props = $props();

  let editingId = $state<string | null>(null);
  let name = $state("");
  let priority = $state(50);
  let enabled = $state(true);
  let extensionsText = $state("");
  let nameContains = $state("");
  let minSizeMb = $state("");
  let maxSizeMb = $state("");
  let minAgeDays = $state("");
  let targetKind = $state<TargetKind>("Files");
  let folderContainsText = $state("");
  let actionType = $state<"MoveTo" | "Trash">("MoveTo");
  let targetFolder = $state("");
  let saving = $state(false);
  let formError = $state<string | null>(null);

  function resetForm() {
    editingId = null;
    name = "";
    priority = 50;
    enabled = true;
    extensionsText = "";
    nameContains = "";
    minSizeMb = "";
    maxSizeMb = "";
    minAgeDays = "";
    targetKind = "Files";
    folderContainsText = "";
    actionType = "MoveTo";
    targetFolder = "";
    formError = null;
  }

  function startEdit(rule: SortRule) {
    editingId = rule.id;
    name = rule.name;
    priority = rule.priority;
    enabled = rule.enabled;
    extensionsText = rule.conditions.extensions.join(", ");
    nameContains = rule.conditions.nameContains ?? "";
    minSizeMb = rule.conditions.minSizeBytes
      ? String(Math.round((rule.conditions.minSizeBytes / (1024 * 1024)) * 100) / 100)
      : "";
    maxSizeMb = rule.conditions.maxSizeBytes
      ? String(Math.round((rule.conditions.maxSizeBytes / (1024 * 1024)) * 100) / 100)
      : "";
    minAgeDays = rule.conditions.minAgeDays ? String(rule.conditions.minAgeDays) : "";
    targetKind = rule.conditions.targetKind ?? "Files";
    folderContainsText = (rule.conditions.folderContainsExt ?? []).join(", ");
    if (rule.action.type === "MoveTo") {
      actionType = "MoveTo";
      targetFolder = rule.action.target;
    } else {
      actionType = "Trash";
      targetFolder = "";
    }
    formError = null;
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    formError = null;
    if (!name.trim()) {
      formError = t("errNameReq");
      return;
    }
    if (actionType === "MoveTo" && !targetFolder.trim()) {
      formError = t("errTargetReq");
      return;
    }

    const extensions = extensionsText
      .split(",")
      .map((s) => s.trim().replace(/^\./, "").toLowerCase())
      .filter(Boolean);

    const folderContainsExt = folderContainsText
      .split(",")
      .map((s) => s.trim().replace(/^\./, "").toLowerCase())
      .filter(Boolean);

    const parseMb = (val: string): number | null => {
      const n = Number(val);
      return val.trim() !== "" && !Number.isNaN(n) && n >= 0
        ? Math.round(n * 1024 * 1024)
        : null;
    };

    const parsedAge =
      minAgeDays.trim() !== "" && !Number.isNaN(Number(minAgeDays))
        ? Math.max(0, Math.floor(Number(minAgeDays)))
        : null;

    const action: RuleAction =
      actionType === "MoveTo"
        ? { type: "MoveTo", target: targetFolder.trim() }
        : { type: "Trash" };

    const rule: SortRule = {
      id: editingId ?? `rule-${Date.now()}`,
      name: name.trim(),
      enabled,
      priority: Number(priority) || 50,
      conditions: {
        extensions,
        nameContains: nameContains.trim() ? nameContains.trim() : null,
        minSizeBytes: parseMb(minSizeMb),
        maxSizeBytes: parseMb(maxSizeMb),
        minAgeDays: parsedAge,
        targetKind,
        folderContainsExt,
      },
      action,
    };

    saving = true;
    try {
      await onSaveRule(rule);
      resetForm();
    } catch (err) {
      formError = String(err);
    } finally {
      saving = false;
    }
  }

  async function toggleEnabled(rule: SortRule) {
    await onSaveRule({ ...rule, enabled: !rule.enabled });
  }
</script>

{#if open}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4"
    role="dialog"
    aria-modal="true"
  >
    <div
      class="flex h-[85vh] w-full max-w-5xl flex-col border border-[#222226] bg-[#09090B] rounded-[2px]"
    >
      <!-- Modal Header -->
      <div
        class="flex h-10 shrink-0 items-center justify-between border-b border-[#222226] bg-[#111114] px-4"
      >
        <div class="flex items-center gap-3">
          <span class="font-mono text-xs font-semibold tracking-wider text-[#FFFFFF]">
            {t("rulesEngineTitle")}
          </span>
          <span class="font-mono text-[11px] text-[#6E6E77]">
            [{rules.length} {t("rulesLoaded")}]
          </span>
        </div>
        <button
          type="button"
          onclick={onClose}
          class="border border-[#222226] px-2.5 py-1 font-mono text-[11px] text-[#EDEDEF] hover:border-white hover:text-white rounded-[2px] cursor-pointer"
        >
          {t("escClose")}
        </button>
      </div>

      <!-- Modal Body -->
      <div class="flex min-h-0 flex-1 flex-col lg:flex-row">
        <!-- Rules List (Table Cards: ЕСЛИ -> ТО) -->
        <div class="flex-1 overflow-y-auto border-b lg:border-b-0 lg:border-r border-[#222226] p-4">
          <div class="mb-3 flex items-center justify-between">
            <span class="font-mono text-[11px] uppercase tracking-wider text-[#6E6E77]">
              {t("priorityQueue")}
            </span>
            <button
              type="button"
              onclick={resetForm}
              class="border border-[#222226] bg-[#111114] px-2.5 py-1 font-mono text-[11px] text-white hover:border-white rounded-[2px] cursor-pointer"
            >
              {t("newRule")}
            </button>
          </div>

          <div class="space-y-2">
            {#each rules as rule (rule.id)}
              <div
                class="border border-[#222226] bg-[#111114] p-3 rounded-[2px] transition-colors {rule.enabled
                  ? 'opacity-100'
                  : 'opacity-50'}"
              >
                <div class="mb-2 flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2.5">
                    <span
                      class="border border-[#222226] bg-[#09090B] px-1.5 py-0.5 font-mono text-[10px] text-[#6E6E77] rounded-[2px]"
                    >
                      P:{rule.priority}
                    </span>
                    <span class="text-sm font-medium text-[#EDEDEF]">{rule.name}</span>
                  </div>

                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      onclick={() => toggleEnabled(rule)}
                      class="border px-2 py-0.5 font-mono text-[10px] rounded-[2px] cursor-pointer {rule.enabled
                        ? 'border-white bg-white text-[#09090B] font-semibold'
                        : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
                    >
                      {rule.enabled ? t("on") : t("off")}
                    </button>
                    <button
                      type="button"
                      onclick={() => startEdit(rule)}
                      class="border border-[#222226] bg-[#09090B] px-2 py-0.5 font-mono text-[10px] text-[#EDEDEF] hover:border-white rounded-[2px] cursor-pointer"
                    >
                      {t("edit")}
                    </button>
                    <button
                      type="button"
                      onclick={() => onDeleteRule(rule.id)}
                      class="border border-[#222226] bg-[#09090B] px-2 py-0.5 font-mono text-[10px] text-[#9E4756] hover:border-[#9E4756] rounded-[2px] cursor-pointer"
                    >
                      {t("del")}
                    </button>
                  </div>
                </div>

                <!-- Tabular IF -> THEN Card -->
                <div
                  class="grid grid-cols-1 sm:grid-cols-[1fr_auto_1fr] items-center gap-2 border border-[#222226] bg-[#09090B] p-2 font-mono text-[11px] rounded-[2px]"
                >
                  <div class="space-y-1">
                    <span class="text-[10px] text-[#6E6E77]">{t("ifLabel")}</span>
                    <div class="flex flex-wrap gap-1">
                      {#if rule.conditions.targetKind === "Folders" || rule.conditions.targetKind === "Both"}
                        <span class="border border-white/40 bg-[#111114] px-1.5 py-0.5 text-white rounded-[2px]">
                          {rule.conditions.targetKind === "Folders" ? t("kindFolders") : t("kindBoth")}
                        </span>
                      {/if}
                      {#if rule.conditions.folderContainsExt && rule.conditions.folderContainsExt.length > 0}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          DIR_HAS: {rule.conditions.folderContainsExt.join(", ")}
                        </span>
                      {/if}
                      {#if rule.conditions.extensions.length > 0}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          EXT: {rule.conditions.extensions.join(", ")}
                        </span>
                      {/if}
                      {#if rule.conditions.nameContains}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          NAME ~ "{rule.conditions.nameContains}"
                        </span>
                      {/if}
                      {#if rule.conditions.minSizeBytes !== null}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          MIN: {formatBytes(rule.conditions.minSizeBytes)}
                        </span>
                      {/if}
                      {#if rule.conditions.maxSizeBytes !== null}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          MAX: {formatBytes(rule.conditions.maxSizeBytes)}
                        </span>
                      {/if}
                      {#if rule.conditions.minAgeDays !== null}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          AGE &gt;= {rule.conditions.minAgeDays}d
                        </span>
                      {/if}
                      {#if rule.conditions.extensions.length === 0 && !rule.conditions.nameContains && rule.conditions.minSizeBytes === null && rule.conditions.maxSizeBytes === null && rule.conditions.minAgeDays === null}
                        <span class="text-[#6E6E77]">{t("anyFile")}</span>
                      {/if}
                    </div>
                  </div>

                  <div class="text-[#6E6E77] px-1 hidden sm:block">-&gt;</div>

                  <div class="space-y-1">
                    <span class="text-[10px] text-[#6E6E77]">{t("thenLabel")}</span>
                    <div>
                      {#if rule.action.type === "MoveTo"}
                        <span class="border border-[#222226] bg-[#111114] px-1.5 py-0.5 text-white rounded-[2px]">
                          MOVE_TO: {rule.action.target}
                        </span>
                      {:else}
                        <span class="border border-[#9E4756] bg-[#9E4756]/15 px-1.5 py-0.5 text-[#EDEDEF] rounded-[2px]">
                          TRASH
                        </span>
                      {/if}
                    </div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>

        <!-- Rule Editor Form -->
        <form onsubmit={handleSubmit} class="w-full lg:w-[360px] shrink-0 overflow-y-auto bg-[#111114] p-4 space-y-3">
          <div class="border-b border-[#222226] pb-2 font-mono text-xs font-semibold text-white">
            {editingId ? t("editRule") : t("createRule")}
          </div>

          {#if formError}
            <div class="border border-[#9E4756] bg-[#9E4756]/15 px-2.5 py-1.5 font-mono text-[11px] text-[#EDEDEF] rounded-[2px]">
              ERR: {formError}
            </div>
          {/if}

          <div class="grid grid-cols-[1fr_84px] gap-2">
            <div>
              <label for="rule-name" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("ruleName")}</label>
              <input
                id="rule-name"
                type="text"
                bind:value={name}
                placeholder="Screenshots"
                class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
            <div>
              <label for="rule-priority" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("priority")}</label>
              <input
                id="rule-priority"
                type="number"
                bind:value={priority}
                class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
          </div>

          <div>
            <div class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("targetKindLabel")}</div>
            <div class="grid grid-cols-3 gap-1.5">
              {#each [["Files", t("kindFiles")], ["Folders", t("kindFolders")], ["Both", t("kindBoth")]] as [kindVal, kindLabel]}
                <button
                  type="button"
                  onclick={() => (targetKind = kindVal as TargetKind)}
                  class="border py-1 font-mono text-[10px] rounded-[2px] cursor-pointer {targetKind === kindVal
                    ? 'border-white bg-white text-[#09090B] font-semibold'
                    : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
                >
                  {kindLabel}
                </button>
              {/each}
            </div>
          </div>

          {#if targetKind !== "Folders"}
            <div>
              <label for="rule-ext" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">
                {t("ifExtensions")}
              </label>
              <input
                id="rule-ext"
                type="text"
                bind:value={extensionsText}
                placeholder="png, jpg, webp"
                class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
          {/if}

          {#if targetKind !== "Files"}
            <div>
              <label for="rule-dir-ext" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">
                {t("folderContainsLabel")}
              </label>
              <input
                id="rule-dir-ext"
                type="text"
                bind:value={folderContainsText}
                placeholder="aep, flp, exe"
                class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
          {/if}

          <div>
            <label for="rule-name-contains" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">
              {t("ifNameContains")}
            </label>
            <input
              id="rule-name-contains"
              type="text"
              bind:value={nameContains}
              placeholder="screenshot"
              class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
            />
          </div>

          <div class="grid grid-cols-3 gap-2">
            <div>
              <label for="rule-min-mb" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("minMb")}</label>
              <input
                id="rule-min-mb"
                type="text"
                bind:value={minSizeMb}
                placeholder="0"
                class="w-full border border-[#222226] bg-[#09090B] px-2 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
            <div>
              <label for="rule-max-mb" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("maxMb")}</label>
              <input
                id="rule-max-mb"
                type="text"
                bind:value={maxSizeMb}
                placeholder="-"
                class="w-full border border-[#222226] bg-[#09090B] px-2 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
            <div>
              <label for="rule-age" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("ageDays")}</label>
              <input
                id="rule-age"
                type="text"
                bind:value={minAgeDays}
                placeholder="0"
                class="w-full border border-[#222226] bg-[#09090B] px-2 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
          </div>

          <div>
            <div class="mb-1 block font-mono text-[10px] text-[#6E6E77]">{t("thenAction")}</div>
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                onclick={() => (actionType = "MoveTo")}
                class="border py-1.5 font-mono text-xs rounded-[2px] cursor-pointer {actionType === 'MoveTo'
                  ? 'border-white bg-white text-[#09090B] font-semibold'
                  : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
              >
                {t("moveToBtn")}
              </button>
              <button
                type="button"
                onclick={() => (actionType = "Trash")}
                class="border py-1.5 font-mono text-xs rounded-[2px] cursor-pointer {actionType === 'Trash'
                  ? 'border-[#9E4756] bg-[#9E4756] text-white font-semibold'
                  : 'border-[#222226] bg-[#09090B] text-[#6E6E77]'}"
              >
                {t("trashBtn")}
              </button>
            </div>
          </div>

          {#if actionType === "MoveTo"}
            <div>
              <label for="rule-target" class="mb-1 block font-mono text-[10px] text-[#6E6E77]">
                {t("targetPathLabel")}
              </label>
              <input
                id="rule-target"
                type="text"
                bind:value={targetFolder}
                placeholder="Images/Screenshots"
                class="w-full border border-[#222226] bg-[#09090B] px-2.5 py-1.5 font-mono text-xs text-[#EDEDEF] focus:border-white focus:outline-none rounded-[2px]"
              />
            </div>
          {/if}

          <div class="flex items-center justify-between pt-2">
            <label class="flex items-center gap-2 font-mono text-xs text-[#EDEDEF] cursor-pointer">
              <input type="checkbox" bind:checked={enabled} class="accent-white" />
              {t("enabledLabel")}
            </label>

            <div class="flex gap-2">
              {#if editingId}
                <button
                  type="button"
                  onclick={resetForm}
                  class="border border-[#222226] px-3 py-1.5 font-mono text-xs text-[#6E6E77] hover:text-white rounded-[2px] cursor-pointer"
                >
                  {t("cancel")}
                </button>
              {/if}
              <button
                type="submit"
                disabled={saving}
                class="bg-white px-4 py-1.5 font-mono text-xs font-semibold text-[#09090B] hover:bg-[#EDEDEF] disabled:opacity-40 rounded-[2px] cursor-pointer"
              >
                {saving ? t("saving") : editingId ? t("updateRule") : t("saveRule")}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  </div>
{/if}
