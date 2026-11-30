<script lang="ts">
  // The wheel's shortcut, the mouse button that opens it, websites' icons,
  // the click, the clipboard after pasting, starting at sign-in, and where
  // the config lives. How the shortcut is set depends on the platform's
  // hotkey mode.
  import { play } from "../shared/sound";
  import type { MouseButton, PlatformInfo, Settings } from "../shared/types";
  import { acceleratorFor, formatAccelerator, isModifierOnly } from "./hotkey";
  import { HOLD_MILLISECONDS } from "./validate";

  const MOUSE_BUTTONS: [MouseButton | null, string][] = [
    [null, "None"],
    ["middle", "Middle button"],
    ["back", "Back button"],
    ["forward", "Forward button"],
  ];

  interface Props {
    settings: Settings;
    autostart: boolean;
    info: PlatformInfo;
    /** The shortcut as last saved, to tell whether it's actually bound. */
    savedHotkey: string | null;
    path: string;
    problem: (field: string) => string | null;
    ontouch: (field: string) => void;
  }

  let { settings, autostart = $bindable(), info, savedHotkey, path, problem, ontouch }: Props = $props();

  const labels = $derived(info.modifierLabels);
  const effective = $derived(settings.hotkey ?? info.defaultHotkey);
  const savedEffective = $derived(savedHotkey ?? info.defaultHotkey);
  const notBound = $derived(info.hotkeyMode === "native" && info.hotkey !== savedEffective);

  let recording = $state(false);
  /** Modifiers held while recording, shown until a key completes the shortcut. */
  let held = $state("");

  function onRecordKey(event: KeyboardEvent) {
    if (!recording) return;
    const plain = !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;
    if (event.key === "Tab" && plain) {
      recording = false;
      return;
    }
    event.preventDefault();
    if (event.key === "Escape" && plain) {
      recording = false;
      return;
    }
    if (isModifierOnly(event)) {
      const mods = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Super"]
        .filter(Boolean)
        .join("+");
      held = mods ? formatAccelerator(`${mods}+…`, labels) : "";
      return;
    }
    const accelerator = acceleratorFor(event);
    if (!accelerator) return;
    settings.hotkey = accelerator === info.defaultHotkey ? null : accelerator;
    recording = false;
    ontouch("hotkey");
  }
</script>

<div class="general">
  <section class="field" aria-labelledby="hotkey-label">
    <span class="label" id="hotkey-label">Wheel shortcut</span>
    <div>
      {#if info.hotkeyMode === "native"}
        <div class="hotkey">
          <kbd class="keys" class:recording aria-live="polite">
            {recording ? held || "Press the new shortcut" : formatAccelerator(effective, labels)}
          </kbd>
          <button
            type="button"
            class="button"
            aria-describedby="field-hotkey-note"
            onclick={() => {
              recording = !recording;
              held = "";
            }}
            onkeydown={onRecordKey}
            onblur={() => (recording = false)}
          >
            {recording ? "Cancel" : "Change shortcut"}
          </button>
          {#if settings.hotkey !== null && !recording}
            <button type="button" class="button quiet" onclick={() => (settings.hotkey = null)}>
              Use {formatAccelerator(info.defaultHotkey, labels)}
            </button>
          {/if}
        </div>
        {#if problem("hotkey")}
          <p class="note problem" id="field-hotkey-note">{problem("hotkey")}</p>
        {:else if recording}
          <p class="note" id="field-hotkey-note">Press the keys together. Esc cancels.</p>
        {:else if notBound}
          <p class="note problem" id="field-hotkey-note">
            {formatAccelerator(savedEffective, labels)} isn't working: another app may have it. Pick another shortcut.
          </p>
        {:else}
          <p class="note" id="field-hotkey-note">Press it in any app to open the wheel at the pointer.</p>
        {/if}
      {:else if info.hotkeyMode === "portal"}
        <p class="static">
          {#if info.hotkey}Your desktop opens the wheel with {info.hotkey}.{:else}Your desktop manages this shortcut.{/if}
          Change it in your desktop's keyboard shortcut settings.
        </p>
      {:else}
        <p class="static">
          This desktop doesn't let apps set shortcuts. In your desktop's keyboard settings, add a shortcut that runs
          <code class="code">vrrl --open</code>.
        </p>
      {/if}
    </div>
  </section>

  {#if info.features.mouseHold}
    <div class="mouse">
      <section class="field">
        <label for="field-mouseButton">Mouse button</label>
        <div>
          <select
            id="field-mouseButton"
            class="button-choice"
            bind:value={settings.mouseButton}
            aria-describedby="field-mouseButton-note"
          >
            {#each MOUSE_BUTTONS as [value, name] (name)}
              <option {value}>{name}</option>
            {/each}
          </select>
          <div class="note" id="field-mouseButton-note">
            {#if settings.mouseButton === null}
              <p>Choose a button to hold for the wheel, then let go over an item to run it.</p>
            {:else}
              <p>
                Hold it to open the wheel at the pointer, then let go over an item to run it. A quick click still
                reaches the app under the pointer.
              </p>
              {#if settings.mouseButton === "middle"}
                <p>Apps no longer get middle-button drags, such as autoscroll or panning.</p>
              {/if}
            {/if}
          </div>
        </div>
      </section>

      {#if settings.mouseButton !== null}
        <section class="field">
          <label for="field-holdMilliseconds">Hold for</label>
          <div>
            <span class="amount">
              <input
                id="field-holdMilliseconds"
                type="number"
                min={HOLD_MILLISECONDS.min}
                max={HOLD_MILLISECONDS.max}
                step="10"
                bind:value={settings.holdMilliseconds}
                onblur={() => ontouch("holdMilliseconds")}
                aria-invalid={problem("holdMilliseconds") ? "true" : undefined}
                aria-describedby="field-holdMilliseconds-note"
              />
              milliseconds
            </span>
            <p class="note" class:problem={!!problem("holdMilliseconds")} id="field-holdMilliseconds-note">
              {problem("holdMilliseconds") ?? "Shorter opens the wheel sooner; longer leaves slow clicks to the app."}
            </p>
            <label class="choice fullscreen">
              <input type="checkbox" bind:checked={settings.pauseInFullscreen} />
              Not while a full-screen app or game is in front
            </label>
          </div>
        </section>
      {/if}
    </div>
  {/if}

  <section class="field" aria-labelledby="site-icons-label">
    <span class="label" id="site-icons-label">Website icons</span>
    <div>
      <label class="choice static">
        <input type="checkbox" bind:checked={settings.siteIcons} />
        Show each website's own icon
      </label>
      <p class="note">
        vrrl asks each site for its icon and keeps a copy for a month. Turned off, websites show their first letter,
        and vrrl contacts no site.
      </p>
    </div>
  </section>

  <section class="field" aria-labelledby="sound-label">
    <span class="label" id="sound-label">Sound</span>
    <div>
      <label class="choice static">
        <input
          type="checkbox"
          bind:checked={settings.clickSound}
          onchange={(event) => {
            if (event.currentTarget.checked) void play("lock");
          }}
        />
        Play the wheel's clicks
      </label>
      <p class="note">As a cylinder locks into place, as one turns, and as you choose an item.</p>
    </div>
  </section>

  {#if info.features.paste}
    <section class="field" aria-labelledby="snippets-label">
      <span class="label" id="snippets-label">Snippets</span>
      <div>
        <label class="choice static">
          <input type="checkbox" bind:checked={settings.restoreClipboard} />
          Put back what was on the clipboard after pasting a snippet
        </label>
        <p class="note">Only text comes back: a copied picture or file is replaced by the snippet.</p>
      </div>
    </section>
  {/if}

  <section class="field" aria-labelledby="start-label">
    <span class="label" id="start-label">Starting</span>
    <label class="choice static">
      <input type="checkbox" bind:checked={autostart} />
      Start vrrl when you sign in
    </label>
  </section>

  <section class="field" aria-labelledby="file-label">
    <span class="label" id="file-label">Config file</span>
    <div>
      <p class="static path">{path}</p>
      <p class="note">Your items and settings. vrrl reads it when it starts.</p>
    </div>
  </section>
</div>

<style>
  .general {
    display: flex;
    flex-direction: column;
    gap: 28px;
    max-width: 680px;
    --label-column: 128px;
  }

  .hotkey {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .keys {
    display: inline-flex;
    align-items: center;
    min-width: 152px;
    min-height: 32px;
    padding: 5px 12px;
    border: 1px solid var(--rule);
    border-bottom-width: 2px;
    border-radius: 4px;
    background: var(--field);
    font: inherit;
    font-weight: 600;
    font-stretch: 108%;
  }

  .keys.recording {
    border-color: var(--focus);
    color: var(--ink-muted);
    font-weight: 400;
    font-stretch: 100%;
  }

  .mouse {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .button-choice {
    width: auto;
    min-width: 200px;
  }

  .amount {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .amount input {
    width: 84px;
    font-variant-numeric: tabular-nums;
  }

  .note p + p {
    margin-top: 4px;
  }

  .fullscreen {
    margin-top: 12px;
  }

  .static {
    padding-top: 6px;
  }

  .path {
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }
</style>
