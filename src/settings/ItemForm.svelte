<script lang="ts">
  // The form for one item. It edits the draft in place; nothing is saved
  // until Save changes. Keyed by item, so switching items starts afresh.
  import { tick, untrack } from "svelte";
  import type { InstalledApp, Item, Os, PlatformInfo, Shell, SystemAction, VaultStatus } from "../shared/types";
  import { pickPath, vaultReveal, vaultUnlock } from "../shared/api";
  import { messageOf } from "./vault";
  import { showsOn } from "../shared/items";
  import { MAX_CHAMBERS } from "../wheel/geometry";
  import AppPicker from "./AppPicker.svelte";
  import IconPicker from "./IconPicker.svelte";
  import { ACTION_NAMES, OS_NAMES, OS_ORDER, SHELL_NAMES, TYPE_NAMES } from "./labels";
  import { ALLOW_LOCAL_SCRIPTS, mayBeBlockedByPolicy } from "./scripts";
  import {
    type Located,
    baseName,
    countItems,
    isGroup,
    labelFromPath,
    labelFromUrl,
    normalizeUrl,
    setPlatforms,
  } from "./tree";

  interface Props {
    item: Item;
    located: Located;
    info: PlatformInfo;
    /** Groups the item can move into. */
    moveTargets: { id: string; label: string }[];
    problem: (field: string) => string | null;
    ontouch: (field: string) => void;
    onshift: (delta: -1 | 1) => void;
    onmoveto: (groupId: string) => void;
    ondelete: () => void;
    /** Focus the name field, for an item just added. */
    focusName: boolean;
    /** Browser preview: open the app picker with this search typed. */
    pickerSearch?: string | null;
    vault: VaultStatus;
    /** A password item's new password, typed but not saved yet. */
    secret?: string;
    /** Set (or with null, drop) the new password; it's saved with Save changes. */
    onsecret: (value: string | null) => void;
    /** Show the Vault tab. */
    onopenvault: () => void;
  }

  let {
    item,
    located,
    info,
    moveTargets,
    problem,
    ontouch,
    onshift,
    onmoveto,
    ondelete,
    focusName,
    pickerSearch = null,
    vault,
    secret,
    onsecret,
    onopenvault,
  }: Props = $props();

  const os = $derived(info.os);
  const osName = $derived(OS_NAMES[os]);
  const typeName = $derived(TYPE_NAMES[item.type]);
  const name = $derived(item.label.trim() || `New ${typeName.toLowerCase()}`);
  const parent = $derived(located.parent!);
  const parentName = $derived(
    located.ancestors.length === 1 ? "the wheel" : parent.label.trim() || "a new group",
  );
  const shownHere = $derived(showsOn(item, os) && located.ancestors.every((g) => showsOn(g, os)));

  /** Where the item sits on this system's wheel. */
  const where = $derived.by(() => {
    if (!shownHere) return `${typeName} in ${parentName}. It doesn't show on ${osName}.`;
    const shown = parent.children.filter((c) => showsOn(c, os));
    const position = shown.findIndex((c) => c.id === item.id) + 1;
    if (shown.length > MAX_CHAMBERS) return `${typeName}, ${position} of ${shown.length} in ${parentName}`;
    return `${typeName} in chamber ${position} of ${parentName}`;
  });

  let nameInput: HTMLInputElement | undefined = $state();
  $effect(() => {
    if (focusName) void tick().then(() => nameInput?.focus());
  });

  let confirmingDelete = $state(false);

  const contents = $derived(isGroup(item) ? countItems(item) : 0);

  // Optional string fields are left out of the item when empty.
  function setOptional(key: string, value: string) {
    const record = item as unknown as Record<string, unknown>;
    if (value === "") delete record[key];
    else record[key] = value;
  }

  function invalid(field: string) {
    return problem(field) ? "true" : undefined;
  }

  const chosenPlatforms = $derived(item.platforms?.length ? item.platforms : OS_ORDER);

  function togglePlatform(target: Os, on: boolean) {
    const next = on ? [...chosenPlatforms, target] : chosenPlatforms.filter((o) => o !== target);
    setPlatforms(item, next);
  }

  const shellOptions = $derived.by((): Shell[] => {
    if (item.type !== "script") return [];
    return info.shells.includes(item.shell) ? info.shells : [...info.shells, item.shell];
  });

  const actionOptions = $derived.by((): SystemAction[] => {
    if (item.type !== "system") return [];
    return info.systemActions.includes(item.action) ? info.systemActions : [...info.systemActions, item.action];
  });

  function setAction(action: SystemAction) {
    if (item.type !== "system") return;
    // A name that only repeated the old action follows the new one.
    if (!item.label.trim() || item.label === ACTION_NAMES[item.action]) item.label = ACTION_NAMES[action];
    item.action = action;
  }

  function setScriptRuns(runs: "command" | "file") {
    if (item.type !== "script") return;
    if (runs === "command") {
      delete item.file;
      item.command ??= "";
    } else {
      delete item.command;
      item.file ??= "";
    }
  }

  function tidyUrl() {
    if (item.type !== "website") return;
    item.url = normalizeUrl(item.url);
    if (!item.label.trim()) item.label = labelFromUrl(item.url);
    ontouch("url");
  }

  let choosingApp = $state(false);
  $effect(() => {
    if (pickerSearch !== null && item.type === "app") choosingApp = true;
  });
  /** The name the last app picked here gave the item, so picking again can replace it. */
  let pickedName: string | null = null;

  function useApp(app: InstalledApp) {
    if (item.type !== "app") return;
    const label = item.label.trim();
    if (!label || label === pickedName || label === labelFromPath(item.path)) item.label = app.name;
    pickedName = app.name;
    item.path = app.path;
    ontouch("path");
  }

  // A password item's password. The stored one is fetched only when asked
  // to show it, and forgotten when the vault locks.
  const stored = $derived(item.type === "password" && vault.stored.includes(item.secretRef));
  let shown = $state(false);
  let revealed = $state<string | null>(null);
  let secretNote = $state<string | null>(null);
  let unlocking = $state(false);
  let unlockError = $state<string | null>(null);
  let masterInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (vault.state !== "unlocked") {
      untrack(() => {
        shown = false;
        revealed = null;
      });
    }
  });

  async function toggleShown() {
    if (item.type !== "password") return;
    secretNote = null;
    if (shown) {
      shown = false;
      revealed = null;
      return;
    }
    if (secret === undefined && stored) {
      try {
        revealed = await vaultReveal(item.secretRef);
      } catch (e) {
        secretNote = messageOf(e);
        return;
      }
    }
    shown = true;
  }

  async function unlockHere() {
    const password = masterInput?.value ?? "";
    if (!masterInput || !password || unlocking) return;
    masterInput.value = "";
    unlocking = true;
    unlockError = null;
    try {
      await vaultUnlock(password);
    } catch (e) {
      unlockError = messageOf(e);
      await tick();
      masterInput?.focus();
    } finally {
      unlocking = false;
    }
  }

  /** A file or folder chosen with Browse…: fill the field, and name the item if it has no name. */
  async function browse(field: "path" | "file" | "cwd" | "browser", title: string, folder = false) {
    const picked = await pickPath({ title, folder });
    if (picked === null) return;
    if (field === "cwd" || field === "browser") {
      setOptional(field, picked);
      return;
    }
    if (!item.label.trim()) item.label = item.type === "path" ? baseName(picked) : labelFromPath(picked);
    if (item.type === "script") item.file = picked;
    else if (item.type === "app" || item.type === "path") item.path = picked;
    ontouch(field);
  }
</script>

{#snippet note(field: string, hint?: string)}
  {@const message = problem(field)}
  {#if message}
    <p class="note problem" id="field-{field}-note">{message}</p>
  {:else if hint}
    <p class="note" id="field-{field}-note">{hint}</p>
  {/if}
{/snippet}

<form class="item-form" onsubmit={(e) => e.preventDefault()} aria-labelledby="item-name">
  <header>
    <h2 id="item-name" class:unnamed={!item.label.trim()}>{name}</h2>
    <p class="where">{where}</p>
  </header>

  <div class="fields">
    <div class="field">
      <label for="field-label">Name</label>
      <div>
        <input
          id="field-label"
          type="text"
          bind:this={nameInput}
          bind:value={item.label}
          onblur={() => ontouch("label")}
          aria-invalid={invalid("label")}
          aria-describedby="field-label-note"
          autocomplete="off"
        />
        {@render note("label", "Shown in the wheel's hub when you aim at it.")}
      </div>
    </div>

    {#if item.type === "website"}
      <div class="field">
        <label for="field-url">Web address</label>
        <div>
          <input
            id="field-url"
            type="text"
            inputmode="url"
            spellcheck="false"
            autocomplete="off"
            placeholder="https://example.com"
            bind:value={item.url}
            onblur={tidyUrl}
            aria-invalid={invalid("url")}
            aria-describedby="field-url-note"
          />
          {@render note("url")}
        </div>
      </div>
      <div class="field">
        <label for="field-browser">Browser</label>
        <div>
          <div class="with-buttons">
            <input
              id="field-browser"
              type="text"
              spellcheck="false"
              autocomplete="off"
              placeholder="Your default browser"
              value={item.browser ?? ""}
              oninput={(e) => setOptional("browser", e.currentTarget.value)}
              aria-describedby="field-browser-note"
            />
            <button type="button" class="button" onclick={() => browse("browser", "Choose a browser")}>Browse…</button>
          </div>
          {@render note("browser", "To open it in another browser, enter that browser's path or name.")}
        </div>
      </div>
    {:else if item.type === "app"}
      <div class="field">
        <label for="field-path">App</label>
        <div>
          <div class="with-buttons">
            <input
              id="field-path"
              type="text"
              spellcheck="false"
              autocomplete="off"
              bind:value={item.path}
              onblur={() => ontouch("path")}
              aria-invalid={invalid("path")}
              aria-describedby="field-path-note"
            />
            <button type="button" class="button" onclick={() => (choosingApp = true)}>Pick an app…</button>
            <button type="button" class="button" onclick={() => browse("path", "Choose an app")}>Browse…</button>
          </div>
          {@render note("path", "The program or its shortcut. You can also drop it onto this window.")}
        </div>
      </div>
      <div class="field">
        <label for="field-args">Arguments</label>
        <div>
          <textarea
            id="field-args"
            class="code"
            rows="2"
            spellcheck="false"
            value={(item.args ?? []).join("\n")}
            oninput={(e) => {
              if (item.type !== "app") return;
              const text = e.currentTarget.value;
              if (text === "") delete item.args;
              else item.args = text.split("\n");
            }}
            aria-describedby="field-args-note"
          ></textarea>
          {@render note("args", "One per line.")}
        </div>
      </div>
      <div class="field">
        <label for="field-cwd">Start in</label>
        <div class="with-buttons">
          <input
            id="field-cwd"
            type="text"
            spellcheck="false"
            autocomplete="off"
            placeholder="The app's own folder"
            value={item.cwd ?? ""}
            oninput={(e) => setOptional("cwd", e.currentTarget.value)}
          />
          <button type="button" class="button" onclick={() => browse("cwd", "Choose the folder to start in", true)}>
            Browse…
          </button>
        </div>
      </div>
    {:else if item.type === "path"}
      <div class="field">
        <label for="field-path">Path</label>
        <div>
          <div class="with-buttons">
            <input
              id="field-path"
              type="text"
              spellcheck="false"
              autocomplete="off"
              bind:value={item.path}
              onblur={() => ontouch("path")}
              aria-invalid={invalid("path")}
              aria-describedby="field-path-note"
            />
            <button type="button" class="button" onclick={() => browse("path", "Choose a file")}>Choose file…</button>
            <button type="button" class="button" onclick={() => browse("path", "Choose a folder", true)}>
              Choose folder…
            </button>
          </div>
          {@render note("path", "A folder opens in the file manager, a file in the app your system uses for it. ~ is your home folder.")}
        </div>
      </div>
    {:else if item.type === "script"}
      <div class="field">
        <label for="field-shell">Shell</label>
        <div>
          <select id="field-shell" bind:value={item.shell} aria-invalid={invalid("shell")} aria-describedby="field-shell-note">
            {#each shellOptions as shell (shell)}
              <option value={shell}>{SHELL_NAMES[shell]}{info.shells.includes(shell) ? "" : ` (not on ${osName})`}</option>
            {/each}
          </select>
          {@render note("shell")}
        </div>
      </div>
      <div class="field" role="group" aria-labelledby="runs-label">
        <span class="label" id="runs-label">Runs</span>
        <div class="choices">
          <label class="choice">
            <input type="radio" name="runs" checked={item.file === undefined} onchange={() => setScriptRuns("command")} />
            A command
          </label>
          <label class="choice">
            <input type="radio" name="runs" checked={item.file !== undefined} onchange={() => setScriptRuns("file")} />
            A script file
          </label>
        </div>
      </div>
      {#if item.file === undefined}
        <div class="field">
          <label for="field-command">Command</label>
          <div>
            <textarea
              id="field-command"
              class="code"
              rows="3"
              spellcheck="false"
              value={item.command ?? ""}
              oninput={(e) => {
                if (item.type === "script") item.command = e.currentTarget.value;
              }}
              onblur={() => ontouch("command")}
              aria-invalid={invalid("command")}
              aria-describedby="field-command-note"
            ></textarea>
            {@render note("command")}
          </div>
        </div>
      {:else}
        <div class="field">
          <label for="field-file">Script file</label>
          <div>
            <div class="with-buttons">
              <input
                id="field-file"
                type="text"
                spellcheck="false"
                autocomplete="off"
                bind:value={item.file}
                onblur={() => ontouch("file")}
                aria-invalid={invalid("file")}
                aria-describedby={mayBeBlockedByPolicy(item) ? "field-file-note field-file-policy" : "field-file-note"}
              />
              <button type="button" class="button" onclick={() => browse("file", "Choose a script")}>Browse…</button>
            </div>
            {@render note("file")}
            {#if mayBeBlockedByPolicy(item)}
              <div class="note" id="field-file-policy">
                <p>
                  Windows may block .ps1 files. To run your own scripts, turn on Settings → System → For developers →
                  PowerShell → “Change execution policy to allow local PowerShell scripts to run without signing”, or
                  run this in PowerShell:
                </p>
                <!-- Breaks only between words, so the command reads (and copies) as typed. -->
                <code class="code command">{#each ALLOW_LOCAL_SCRIPTS.split(" ") as word, i (i)}<span>{word}</span>{" "}{/each}</code>
                <p>A script downloaded from the internet also needs <code class="code">Unblock-File</code>.</p>
              </div>
            {/if}
          </div>
        </div>
      {/if}
      <div class="field">
        <span class="label"></span>
        <label class="choice">
          <input type="checkbox" bind:checked={item.showWindow} />
          Show a window while it runs
        </label>
      </div>
    {:else if item.type === "snippet"}
      <div class="field">
        <label for="field-text">Text</label>
        <div>
          <textarea
            id="field-text"
            rows="4"
            bind:value={item.text}
            onblur={() => ontouch("text")}
            aria-invalid={invalid("text")}
            aria-describedby="field-text-note"
          ></textarea>
          {@render note("text")}
        </div>
      </div>
      <div class="field" role="group" aria-labelledby="mode-label">
        <span class="label" id="mode-label">When chosen</span>
        <div>
          <div class="choices stacked">
            <label class="choice">
              <input type="radio" name="mode" value="paste" bind:group={item.mode} disabled={!info.features.paste} />
              Paste it into the app you were using
            </label>
            <label class="choice">
              <input type="radio" name="mode" value="copy" bind:group={item.mode} />
              Copy it, to paste yourself
            </label>
          </div>
          {#if !info.features.paste}
            <p class="note">This desktop doesn't let apps paste, so vrrl copies the snippet and you press {info.pasteKey}.</p>
          {/if}
        </div>
      </div>
    {:else if item.type === "system"}
      <div class="field">
        <label for="field-action">Action</label>
        <div>
          <select
            id="field-action"
            value={item.action}
            onchange={(e) => setAction(e.currentTarget.value as SystemAction)}
            aria-invalid={invalid("action")}
            aria-describedby="field-action-note"
          >
            {#each actionOptions as action (action)}
              <option value={action}>{ACTION_NAMES[action]}{info.systemActions.includes(action) ? "" : ` (not on ${osName})`}</option>
            {/each}
          </select>
          {@render note("action")}
        </div>
      </div>
    {:else if item.type === "password"}
      <div class="field">
        <label for="field-username">User name</label>
        <div>
          <input
            id="field-username"
            type="text"
            spellcheck="false"
            autocomplete="off"
            value={item.username ?? ""}
            oninput={(e) => setOptional("username", e.currentTarget.value)}
            aria-describedby="field-username-note"
          />
          {@render note("username", "Right-click the chamber on the wheel to copy it.")}
        </div>
      </div>
      {#if vault.state === "unlocked"}
        <div class="field">
          <label for="field-secret">Password</label>
          <div>
            <div class="with-buttons">
              <input
                id="field-secret"
                class="short"
                type={shown ? "text" : "password"}
                spellcheck="false"
                autocomplete="new-password"
                placeholder={stored ? "Stored in the vault" : ""}
                value={secret ?? (shown ? (revealed ?? "") : "")}
                oninput={(e) => {
                  // Typing replaces the stored password; it doesn't come back if the field is emptied.
                  revealed = null;
                  onsecret(e.currentTarget.value === "" ? null : e.currentTarget.value);
                }}
                onblur={() => ontouch("secret")}
                aria-invalid={invalid("secret")}
                aria-describedby="field-secret-note"
              />
              <button type="button" class="button" onclick={() => void toggleShown()} disabled={!stored && secret === undefined}>
                {shown ? "Hide" : "Show"}
              </button>
            </div>
            {#if problem("secret") || secretNote}
              <p class="note problem" id="field-secret-note">{problem("secret") ?? secretNote}</p>
            {:else if secret !== undefined}
              <p class="note" id="field-secret-note">The new password goes into the vault when you save changes.</p>
            {:else}
              <p class="note" id="field-secret-note">Kept encrypted in the vault, never in the config file.</p>
            {/if}
          </div>
        </div>
      {:else if vault.state === "locked"}
        <div class="field">
          <span class="label">Password</span>
          <div>
            <div class="with-buttons">
              <input
                type="password"
                class="short"
                bind:this={masterInput}
                placeholder="Master password"
                aria-label="Master password"
                autocomplete="current-password"
                disabled={unlocking}
                onkeydown={(e) => {
                  if (e.key !== "Enter") return;
                  e.preventDefault();
                  void unlockHere();
                }}
                aria-describedby="field-master-note"
              />
              <button type="button" class="button" disabled={unlocking} onclick={() => void unlockHere()}>
                {unlocking ? "Unlocking…" : "Unlock"}
              </button>
            </div>
            <p class="note" class:problem={!!unlockError} id="field-master-note">
              {unlockError ?? "The vault is locked. Unlock it to set or see this password."}
            </p>
          </div>
        </div>
      {:else}
        <div class="field">
          <span class="label">Password</span>
          <div>
            <p class="static">
              {vault.state === "missing"
                ? "Passwords are kept in the vault, which isn't set up yet."
                : "vrrl can't read its vault file."}
            </p>
            <button type="button" class="button vault-link" onclick={onopenvault}>
              {vault.state === "missing" ? "Set up the vault" : "Go to the Vault tab"}
            </button>
          </div>
        </div>
      {/if}
    {:else if item.type === "group"}
      <div class="field">
        <span class="label">Contents</span>
        <p class="static">
          {#if contents === 0}
            Nothing yet.
          {:else}
            {contents === 1 ? "1 item" : `${contents} items`}, opened as a smaller wheel next to this chamber.
          {/if}
        </p>
      </div>
    {/if}

    <div class="field">
      <span class="label">Icon</span>
      <IconPicker {item} />
    </div>

    <div class="field" role="group" aria-labelledby="platforms-label">
      <span class="label" id="platforms-label">Shows on</span>
      <div>
        <div class="choices stacked">
          {#each OS_ORDER as target (target)}
            {@const checked = chosenPlatforms.includes(target)}
            <label class="choice">
              <input
                type="checkbox"
                {checked}
                disabled={checked && chosenPlatforms.length === 1}
                onchange={(e) => togglePlatform(target, e.currentTarget.checked)}
              />
              {OS_NAMES[target]}{target === os ? " (this computer)" : ""}
            </label>
          {/each}
        </div>
        {#if isGroup(item) && item.platforms?.length}
          <p class="note">Everything in this group follows it.</p>
        {/if}
      </div>
    </div>
  </div>

  <div class="actions">
    <button type="button" class="button" disabled={located.index === 0} onclick={() => onshift(-1)}>Move up</button>
    <button type="button" class="button" disabled={located.index === parent.children.length - 1} onclick={() => onshift(1)}>
      Move down
    </button>
    <label class="visually-hidden" for="move-to">Move to another group</label>
    <select
      id="move-to"
      class="move-to"
      value=""
      onchange={(e) => {
        const target = e.currentTarget.value;
        e.currentTarget.value = "";
        if (target) onmoveto(target);
      }}
    >
      <option value="" disabled>Move to…</option>
      {#each moveTargets as target (target.id)}
        <option value={target.id}>{target.label}</option>
      {/each}
    </select>
    <span class="spacer"></span>
    {#if confirmingDelete}
      <span class="confirm" role="status">Delete it and the {contents === 1 ? "item" : `${contents} items`} in it?</span>
      <button type="button" class="button quiet" onclick={() => (confirmingDelete = false)}>Keep</button>
      <button type="button" class="button danger" onclick={ondelete}>Delete all</button>
    {:else}
      <button type="button" class="button danger" onclick={() => (contents > 0 ? (confirmingDelete = true) : ondelete())}>
        Delete
      </button>
    {/if}
  </div>
</form>

{#if choosingApp}
  <AppPicker
    title={info.appPickerLabel}
    search={pickerSearch ?? ""}
    onpick={useApp}
    onclose={() => (choosingApp = false)}
  />
{/if}

<style>
  .with-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .with-buttons input {
    flex: 1 1 200px;
    width: auto;
    min-width: 0;
  }

  /* A password and its one short button stay on a line. */
  .with-buttons input.short {
    flex-basis: 140px;
  }

  .command {
    display: block;
    margin: 4px 0;
    color: var(--ink);
    user-select: text;
    -webkit-user-select: text;
  }

  .command span {
    white-space: nowrap;
  }

  .item-form {
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-width: 0;
  }

  header h2 {
    font-size: 24px;
    line-height: 30px;
    font-weight: 600;
    font-stretch: 108%;
    overflow-wrap: anywhere;
  }

  header h2.unnamed {
    color: var(--ink-muted);
    font-style: italic;
  }

  .where {
    margin-top: 2px;
    color: var(--ink-muted);
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .static {
    padding-top: 6px;
  }

  .vault-link {
    margin-top: 8px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding-top: 16px;
    border-top: 1px solid var(--rule);
  }

  .move-to {
    width: auto;
    max-width: 220px;
  }

  .spacer {
    flex: 1;
  }

  .confirm {
    color: var(--oxide);
  }
</style>
