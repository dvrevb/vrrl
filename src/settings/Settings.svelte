<script lang="ts">
  // The Settings window. It edits a draft of the config; Save changes checks
  // it, Rust writes and applies it (the wheel, the shortcut, starting at
  // sign-in), and Discard changes goes back to what was saved.
  import { onMount, tick } from "svelte";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import {
    closeWindow,
    getConfig,
    getPlatformInfo,
    inTauri,
    onCloseRequested,
    onFileDrag,
    onShowTab,
    onVaultStatus,
    openingTab,
    saveConfig,
    setPreviewVault,
    vaultStatus,
  } from "../shared/api";
  import { refreshSiteIcons } from "../shared/appIcons.svelte";
  import { showsOn } from "../shared/items";
  import type {
    ConfigView,
    GroupItem,
    PlatformInfo,
    Problem,
    SaveError,
    Settings,
    VaultStatus,
  } from "../shared/types";
  import GeneralPanel from "./GeneralPanel.svelte";
  import ItemForm from "./ItemForm.svelte";
  import Preview from "./Preview.svelte";
  import TreeEditor from "./TreeEditor.svelte";
  import VaultPanel from "./VaultPanel.svelte";
  import { ACTION_NAMES } from "./labels";
  import { type SettingsPreview, type Tab, asTab, readSettingsPreview } from "./preview";
  import {
    type AddableType,
    canMoveInto,
    groupPath,
    groups,
    insertItem,
    isGroup,
    itemFromPath,
    locate,
    moveItem,
    newId,
    newItem,
    normalizeTree,
    removeItem,
    secretRefs,
    shift,
    stableJson,
  } from "./tree";
  import { validateConfig } from "./validate";

  interface Draft {
    settings: Settings;
    root: GroupItem;
    autostart: boolean;
  }

  const TABS: [Tab, string][] = [
    ["wheel", "Wheel"],
    ["vault", "Vault"],
    ["general", "General"],
  ];

  let info = $state<PlatformInfo | null>(null);
  /** The config as last saved (or loaded). Never edited. */
  let saved = $state.raw<ConfigView | null>(null);
  let draft = $state<Draft | null>(null);
  let loadError = $state<string | null>(null);
  let vault = $state.raw<VaultStatus | null>(null);
  /**
   * Passwords typed for password items, by `secretRef`, until Save changes
   * puts them in the vault. Those of items deleted since are left out.
   */
  const secrets = new SvelteMap<string, string>();

  let tab = $state<Tab>("wheel");
  let selectedId = $state("root");
  /** An item just added, whose name field takes focus. */
  let fresh = $state<string | null>(null);
  /** Browser preview only: open the app picker with this search. */
  let previewPick = $state<string | null>(null);
  const expanded = new SvelteSet<string>();

  /** Fields the user has left, as `itemId:field`; their problems show. */
  const touched = new SvelteSet<string>();
  /** A save was tried: every problem shows. */
  let attempted = $state(false);
  /** Problems Rust found that the checks here didn't. */
  let serverProblems = $state<Problem[]>([]);
  let saving = $state(false);
  let notice = $state<{ tone: "error" | "done"; text: string } | null>(null);

  /** The group dragged files would land in. */
  let fileTarget = $state<string | null>(null);
  let closeDialog: HTMLDialogElement | undefined = $state();

  const toDraft = (view: ConfigView): Draft => ({
    settings: view.settings,
    root: view.root,
    autostart: view.autostart,
  });

  const savedJson = $derived(saved ? stableJson(toDraft(saved)) : "");
  const refsInTree = $derived(draft ? secretRefs(draft.root) : new Set<string>());
  const typedSecrets = $derived([...secrets].filter(([secretRef]) => refsInTree.has(secretRef)));
  const dirty = $derived(!!draft && (stableJson(draft) !== savedJson || typedSecrets.length > 0));

  /** The refs that will have a password once saved, while the vault can tell. */
  const willHavePassword = $derived(
    vault?.state === "unlocked" ? new Set([...vault.stored, ...typedSecrets.map(([secretRef]) => secretRef)]) : null,
  );
  const problems = $derived(
    info && draft ? validateConfig(draft.settings, draft.root, info, willHavePassword) : [],
  );
  const problemKey = (p: { itemId: string | null; field: string }) => `${p.itemId ?? ""}:${p.field}`;
  const shownProblems = $derived(
    attempted ? [...problems, ...serverProblems] : problems.filter((p) => touched.has(problemKey(p))),
  );
  const flagged = $derived(new Set(shownProblems.flatMap((p) => (p.itemId ? [p.itemId] : []))));

  function problemFor(itemId: string | null, field: string): string | null {
    return shownProblems.find((p) => p.itemId === itemId && p.field === field)?.message ?? null;
  }

  const located = $derived(draft ? locate(draft.root, selectedId) : null);
  /** The group the preview shows and new items go into. */
  const currentGroup = $derived(located ? (isGroup(located.item) ? located.item : located.parent) : null);
  const currentDepth = $derived(
    located ? located.ancestors.length - (isGroup(located.item) ? 0 : 1) : 0,
  );
  /** Whether the current group appears on this system's wheel at all. */
  const currentShown = $derived.by(() => {
    if (!draft || !info || !currentGroup) return true;
    const os = info.os;
    const found = locate(draft.root, currentGroup.id);
    return !!found && showsOn(found.item, os) && found.ancestors.every((g) => showsOn(g, os));
  });
  const groupName = (group: GroupItem | null | undefined) =>
    !group ? "" : group.id === draft?.root.id ? "the wheel" : group.label.trim() || "the new group";

  const moveTargets = $derived.by(() => {
    if (!draft || !located?.parent) return [];
    const root = draft.root;
    const { item, parent } = located;
    return groups(root)
      .filter((g) => g.id !== parent.id && canMoveInto(root, item.id, g.id))
      .map((g) => ({ id: g.id, label: groupPath(root, g.id) }));
  });

  const statusText = $derived(notice?.text ?? (dirty ? "Unsaved changes" : ""));

  // A "Saved." notice clears once there's something new to save.
  $effect(() => {
    if (dirty && notice?.tone === "done") notice = null;
  });

  /** Select an item and open the groups above it (after a move, too). */
  function select(id: string) {
    if (!draft) return;
    const found = locate(draft.root, id);
    if (!found) return;
    if (id !== selectedId) {
      // Leaving an item shows what it still needs.
      for (const p of problems) if (p.itemId === selectedId) touched.add(problemKey(p));
      if (fresh !== id) fresh = null;
    }
    found.ancestors.forEach((g) => expanded.add(g.id));
    selectedId = id;
  }

  function touch(itemId: string | null, field: string) {
    touched.add(`${itemId ?? ""}:${field}`);
  }

  function add(type: AddableType) {
    if (!draft || !info || !located) return;
    const root = draft.root;
    const item = newItem(type, newId(root), info);
    if (item.type === "system") item.label = ACTION_NAMES[item.action];
    const into = isGroup(located.item) ? located.item : null;
    const parentId = into ? into.id : located.parent!.id;
    const index = into ? into.children.length : located.index + 1;
    insertItem(root, parentId, index, item);
    expanded.add(parentId);
    tab = "wheel";
    select(item.id);
    fresh = item.id;
  }

  function remove() {
    if (!draft || !located?.parent) return;
    const { item, parent, index } = located;
    removeItem(draft.root, item.id);
    selectedId = (parent.children[index] ?? parent.children[index - 1] ?? parent).id;
  }

  function move(id: string, parentId: string, index: number) {
    if (draft && moveItem(draft.root, id, parentId, index)) select(id);
  }

  function moveTo(groupId: string) {
    const target = draft && locate(draft.root, groupId)?.item;
    if (target && isGroup(target)) move(selectedId, groupId, target.children.length);
  }

  function shiftItem(id: string, delta: -1 | 1) {
    if (draft) shift(draft.root, id, delta);
  }

  async function reveal(problem: Problem) {
    if (problem.itemId === null) {
      const field = problem.field;
      tab = field === "hotkey" || field === "holdMilliseconds" ? "general" : field === "root" ? "wheel" : "vault";
      await tick();
      if (field === "hotkey") document.querySelector<HTMLElement>(".hotkey button")?.focus();
      else document.getElementById(`field-${field}`)?.focus();
      return;
    }
    tab = "wheel";
    select(problem.itemId);
    await tick();
    document.getElementById(`field-${problem.field}`)?.focus();
  }

  async function save() {
    if (!draft || !info || saving) return;
    attempted = true;
    serverProblems = [];
    if (problems.length) {
      const count = problems.length;
      notice = { tone: "error", text: count === 1 ? "Fix 1 problem to save." : `Fix ${count} problems to save.` };
      void reveal(problems[0]!);
      return;
    }
    saving = true;
    notice = null;
    const wanted = $state.snapshot(draft);
    const passwords = Object.fromEntries(typedSecrets);
    try {
      const view = await saveConfig(wanted.settings, normalizeTree(wanted.root), wanted.autostart, passwords);
      saved = view;
      secrets.clear();
      // If the OS kept its own choice about starting at sign-in, the
      // request stays in the draft as an unsaved change.
      draft = { ...structuredClone(toDraft(view)), autostart: wanted.autostart };
      attempted = false;
      touched.clear();
      // New websites get their icons now that they're saved.
      refreshSiteIcons();
      info = inTauri ? await getPlatformInfo() : { ...info, hotkey: view.settings.hotkey ?? info.defaultHotkey };
      notice =
        view.autostart === wanted.autostart
          ? { tone: "done", text: "Saved." }
          : { tone: "error", text: "Saved, but vrrl couldn't change whether it starts when you sign in." };
    } catch (e) {
      const error = e as SaveError | undefined;
      if (error?.kind === "invalid") {
        serverProblems = error.problems;
        notice = { tone: "error", text: error.problems[0]?.message ?? "Fix the problems to save." };
        if (error.problems[0]) void reveal(error.problems[0]);
      } else {
        notice = { tone: "error", text: error?.kind === "failed" ? error.message : `vrrl couldn't save: ${String(e)}` };
      }
    } finally {
      saving = false;
    }
  }

  function discard() {
    if (!saved) return;
    draft = structuredClone(toDraft(saved));
    secrets.clear();
    attempted = false;
    touched.clear();
    serverProblems = [];
    notice = null;
    if (!locate(draft.root, selectedId)) selectedId = draft.root.id;
  }

  async function saveAndClose() {
    await save();
    if (dirty) closeDialog?.close();
    else void closeWindow();
  }

  function onKeyDown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === "s") {
      event.preventDefault();
      void save();
    }
  }

  function onTabKey(event: KeyboardEvent) {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const step = event.key === "ArrowRight" ? 1 : -1;
    const index = TABS.findIndex(([id]) => id === tab);
    tab = TABS[(index + step + TABS.length) % TABS.length]![0];
    void tick().then(() => document.getElementById(`tab-${tab}`)?.focus());
  }

  function dropTargetAt(x: number, y: number): string | null {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop-group]");
    return el?.dataset.dropGroup ?? currentGroup?.id ?? null;
  }

  function addFiles(paths: string[], groupId: string) {
    if (!draft || !info) return;
    const group = locate(draft.root, groupId)?.item;
    if (!group || !isGroup(group)) return;
    let last: string | null = null;
    for (const path of paths) {
      const item = itemFromPath(path, newId(draft.root), info.shells);
      group.children.push(item);
      last = item.id;
    }
    tab = "wheel";
    expanded.add(groupId);
    if (last) select(last);
  }

  function applyPreview(preview: SettingsPreview) {
    tab = preview.tab;
    if (preview.select) select(preview.select);
    if (preview.add) add(preview.add);
    if (preview.rename !== null && located) located.item.label = preview.rename;
    if (preview.attempt) void save();
    if (preview.master !== null) void typeNewMasterPassword(preview.master);
    if (preview.mouse && draft) draft.settings.mouseButton = preview.mouse;
  }

  /** Browser preview only: type into the first new-master-password field. */
  async function typeNewMasterPassword(text: string) {
    await tick();
    const field = document.querySelector<HTMLInputElement>('input[autocomplete="new-password"]');
    if (!field) return;
    field.value = text;
    field.dispatchEvent(new Event("input", { bubbles: true }));
  }

  onMount(() => {
    const stops: (() => void)[] = [];
    let disposed = false;
    const keep = (stop: () => void) => (disposed ? stop() : stops.push(stop));

    void onVaultStatus((status) => (vault = status)).then(keep);
    void onShowTab((name) => (tab = asTab(name) ?? tab)).then(keep);

    void (async () => {
      try {
        const preview = inTauri ? null : readSettingsPreview(window.location.search);
        if (preview?.vault) setPreviewVault(preview.vault);
        const [platform, view, status] = await Promise.all([getPlatformInfo(), getConfig(), vaultStatus()]);
        if (disposed) return;
        vault = status;
        tab = asTab(openingTab()) ?? tab;
        info = preview?.mode ? { ...platform, hotkeyMode: preview.mode, hotkey: null } : platform;
        if (preview?.problem) {
          view.problem =
            "vrrl couldn't read its config file: it isn't valid JSON (expected `,` or `}` at line 12 column 5). It was kept as config.broken.json, and vrrl started with the default items.";
        }
        saved = view;
        draft = structuredClone(toDraft(view));
        selectedId = view.root.id;
        if (preview) {
          applyPreview(preview);
          previewPick = preview.pick;
        }
      } catch (e) {
        loadError = String(e);
      }
    })();

    void onCloseRequested(() => {
      if (!dirty) return false;
      closeDialog?.showModal();
      return true;
    }).then(keep);

    void onFileDrag((event) => {
      if (event.type === "leave") fileTarget = null;
      else if (event.type === "over") fileTarget = dropTargetAt(event.x, event.y);
      else {
        const target = dropTargetAt(event.x, event.y);
        fileTarget = null;
        if (target) addFiles(event.paths, target);
      }
    }).then(keep);

    return () => {
      disposed = true;
      stops.forEach((stop) => stop());
    };
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div class="app">
  <header class="top">
    <div class="tabs" role="tablist" aria-label="Settings">
      {#each TABS as [id, label] (id)}
        <button
          type="button"
          class="tab"
          role="tab"
          id="tab-{id}"
          aria-selected={tab === id}
          aria-controls="panel-{id}"
          tabindex={tab === id ? 0 : -1}
          onclick={() => (tab = id)}
          onkeydown={onTabKey}
        >
          {label}
        </button>
      {/each}
    </div>
  </header>

  {#if saved?.problem}
    <div class="banner" role="alert">{saved.problem}</div>
  {/if}

  <main>
    {#if loadError}
      <p class="load-error">vrrl couldn't load its settings: {loadError}</p>
    {:else if !info || !draft || !saved || !vault || !located || !currentGroup}
      <p class="load-error muted">Loading…</p>
    {:else if tab === "wheel"}
      <div class="wheel-tab" role="tabpanel" id="panel-wheel" aria-labelledby="tab-wheel">
        <TreeEditor
          root={draft.root}
          os={info.os}
          {selectedId}
          {expanded}
          {flagged}
          {fileTarget}
          addTarget={groupName(currentGroup)}
          onselect={select}
          onmove={move}
          onshift={shiftItem}
          onadd={add}
        />
        <div class="detail">
          <div class="preview-column">
            <Preview
              group={currentGroup}
              depth={currentDepth}
              shown={currentShown}
              os={info.os}
              {selectedId}
              onselect={select}
            />
          </div>
          <div class="form-column">
            {#if located.parent}
              {#key located.item.id}
                <ItemForm
                  item={located.item}
                  {located}
                  {info}
                  {moveTargets}
                  problem={(field) => problemFor(located.item.id, field)}
                  ontouch={(field) => touch(located.item.id, field)}
                  onshift={(delta) => shiftItem(located.item.id, delta)}
                  onmoveto={moveTo}
                  ondelete={remove}
                  focusName={fresh === located.item.id}
                  pickerSearch={previewPick}
                  {vault}
                  secret={located.item.type === "password" ? secrets.get(located.item.secretRef) : undefined}
                  onsecret={(value) => {
                    if (located.item.type !== "password") return;
                    if (value === null) secrets.delete(located.item.secretRef);
                    else secrets.set(located.item.secretRef, value);
                  }}
                  onopenvault={() => (tab = "vault")}
                />
              {/key}
            {:else}
              <div class="root-summary">
                <h2>Wheel</h2>
                <p>
                  The wheel's chambers, numbered clockwise from the top. On the wheel, the number keys pick them too.
                </p>
                <p>Pick one to edit it, or add an item. Drag items to reorder them, or onto a group to put them inside.</p>
              </div>
            {/if}
          </div>
        </div>
      </div>
    {:else if tab === "vault"}
      <div class="general-tab" role="tabpanel" id="panel-vault" aria-labelledby="tab-vault">
        <VaultPanel
          status={vault}
          settings={draft.settings}
          problem={(field) => problemFor(null, field)}
          ontouch={(field) => touch(null, field)}
        />
      </div>
    {:else}
      <div class="general-tab" role="tabpanel" id="panel-general" aria-labelledby="tab-general">
        <GeneralPanel
          settings={draft.settings}
          bind:autostart={draft.autostart}
          {info}
          savedHotkey={saved.settings.hotkey}
          path={saved.path}
          problem={(field) => problemFor(null, field)}
          ontouch={(field) => touch(null, field)}
        />
      </div>
    {/if}
  </main>

  <footer class="savebar">
    <p class="status" class:error={notice?.tone === "error"} role="status">{statusText}</p>
    <button type="button" class="button" disabled={!dirty || saving} onclick={discard}>Discard changes</button>
    <button type="button" class="button primary" disabled={!dirty || saving} onclick={() => void save()}>
      {saving ? "Saving…" : "Save changes"}
    </button>
  </footer>
</div>

{#if fileTarget && draft}
  <div class="drop-hint" aria-live="polite">
    Drop to add to {groupName(locate(draft.root, fileTarget)?.item as GroupItem | undefined)}
  </div>
{/if}

<dialog bind:this={closeDialog} aria-labelledby="close-title">
  <h2 id="close-title">Save your changes?</h2>
  <p>You have changes that aren't saved yet. They're lost if you close without saving.</p>
  <div class="dialog-actions">
    <button type="button" class="button quiet" onclick={() => closeDialog?.close()}>Keep editing</button>
    <button type="button" class="button" onclick={() => void closeWindow()}>Close without saving</button>
    <button type="button" class="button primary" onclick={() => void saveAndClose()}>Save and close</button>
  </div>
</dialog>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  .top {
    display: flex;
    align-items: flex-end;
    padding: 0 16px;
    border-bottom: 1px solid var(--rule);
  }

  .tabs {
    display: flex;
    gap: 4px;
  }

  .tab {
    margin-bottom: -1px;
    padding: 12px 14px 10px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--ink-muted);
    font-weight: 550;
    font-stretch: 104%;
    cursor: pointer;
  }

  .tab:hover {
    color: var(--ink);
  }

  .tab[aria-selected="true"] {
    color: var(--ink);
    border-bottom-color: var(--ink);
  }

  .tab:focus-visible {
    outline-offset: -2px;
  }

  .banner {
    padding: 10px 16px 10px 13px;
    border-bottom: 1px solid var(--rule);
    border-left: 3px solid var(--oxide);
    background: var(--oxide-wash);
  }

  main {
    flex: 1;
    min-height: 0;
    background: var(--pane);
  }

  .load-error {
    padding: 32px;
  }

  .wheel-tab {
    display: grid;
    grid-template-columns: 280px minmax(0, 1fr);
    height: 100%;
  }

  .detail {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 24px 32px;
    min-height: 0;
    overflow: auto;
    padding: 24px 28px 40px;
  }

  .preview-column {
    flex: none;
  }

  .form-column {
    flex: 1 1 340px;
    min-width: 0;
    max-width: 560px;
  }

  .root-summary {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 48ch;
  }

  .root-summary h2 {
    font-size: 24px;
    line-height: 30px;
    font-weight: 600;
    font-stretch: 108%;
  }

  .root-summary p {
    color: var(--ink-muted);
  }

  .general-tab {
    height: 100%;
    overflow: auto;
    padding: 32px 32px 40px;
  }

  .savebar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--rule);
  }

  .status {
    flex: 1;
    min-width: 0;
    color: var(--ink-muted);
  }

  .status.error {
    color: var(--oxide);
  }

  .drop-hint {
    position: fixed;
    left: 50%;
    bottom: 68px;
    transform: translateX(-50%);
    padding: 8px 14px;
    border-radius: 6px;
    background: var(--ink);
    color: var(--pane);
    pointer-events: none;
  }

  dialog {
    max-width: 440px;
    padding: 20px 22px;
    border: 1px solid var(--rule);
    border-radius: 8px;
    background: var(--pane);
    color: var(--ink);
  }

  dialog::backdrop {
    background: rgba(8, 12, 18, 0.45);
  }

  dialog h2 {
    font-size: 18px;
    line-height: 24px;
    font-weight: 600;
  }

  dialog p {
    margin-top: 8px;
    color: var(--ink-muted);
  }

  .dialog-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }
</style>
