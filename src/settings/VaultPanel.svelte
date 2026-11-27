<script lang="ts">
  // The Vault tab: set the vault up, unlock and lock it, change its master
  // password, start over, and the two timers (saved with Save changes like
  // any setting). Vault actions take effect at once; they aren't drafts.
  // Master passwords live only in the fields, never in component state:
  // a new one's strength is rated as it's typed, and only the rating kept.
  import { tick, untrack } from "svelte";
  import { vaultChangePassword, vaultCreate, vaultLock, vaultUnlock } from "../shared/api";
  import type { Settings, VaultStatus } from "../shared/types";
  import { GLYPHS } from "../wheel/icons";
  import { loadEstimator, rateMasterPassword, type Strength } from "./strength";
  import { CLEAR_SECONDS, LOCK_MINUTES } from "./validate";
  import { masterPasswordProblem, messageOf, vaultSummary } from "./vault";

  /** The forms that take a new master password. */
  type NewPasswordForm = "create" | "change" | "replace";

  interface Props {
    status: VaultStatus;
    settings: Settings;
    problem: (field: string) => string | null;
    ontouch: (field: string) => void;
  }

  let { status, settings, problem, ontouch }: Props = $props();

  const vaultState = $derived(status.state);
  const glyph = $derived(vaultState === "unlocked" ? GLYPHS.key! : GLYPHS.lock!);

  /** What's under way, so its button waits and says so. */
  let busy = $state<"create" | "unlock" | "lock" | "change" | "replace" | null>(null);
  /** The last action's outcome, shown under its form. */
  let message = $state<{ for: "create" | "unlock" | "change" | "replace"; tone: "error" | "done"; text: string } | null>(
    null,
  );
  let changing = $state(false);
  let startOver: HTMLDialogElement | undefined = $state();
  /** How guessable the new master password typed so far is. */
  let rating = $state<{ for: NewPasswordForm; strength: Strength } | null>(null);
  /** Tells the latest rating from older ones still under way. */
  let ratings = 0;

  // A new state starts the forms afresh.
  $effect(() => {
    void vaultState;
    untrack(() => {
      changing = false;
      forgetRating();
      if (message?.tone === "error") message = null;
    });
  });

  function warmEstimator() {
    loadEstimator().catch(() => {});
  }

  async function rate(form: NewPasswordForm, event: Event) {
    const password = (event.currentTarget as HTMLInputElement).value;
    const run = ++ratings;
    const strength = await rateMasterPassword(password);
    if (run === ratings) rating = strength ? { for: form, strength } : null;
  }

  function forgetRating() {
    ratings++;
    rating = null;
  }

  /**
   * Whether a new master password can be used. If not, say why under the
   * form's button and put the cursor back in the field.
   */
  async function usable(action: NewPasswordForm, form: HTMLFormElement, password: string, repeat: string) {
    forgetRating();
    busy = action;
    const wrong = masterPasswordProblem(password, repeat, await rateMasterPassword(password));
    busy = null;
    if (!wrong) return true;
    message = { for: action, tone: "error", text: wrong };
    (form.elements.namedItem("password") as HTMLInputElement).focus();
    return false;
  }

  /** The value of the field named `name` in `form`, and empty the field. */
  function take(form: HTMLFormElement, name: string): string {
    const field = form.elements.namedItem(name) as HTMLInputElement;
    const value = field.value;
    field.value = "";
    return value;
  }

  async function run(
    action: NonNullable<typeof busy>,
    work: () => Promise<string | null>,
    focusOnError?: () => HTMLElement | null | undefined,
  ) {
    busy = action;
    message = null;
    try {
      const done = await work();
      if (done && action !== "unlock" && action !== "lock") message = { for: action, tone: "done", text: done };
    } catch (e) {
      if (action !== "lock") message = { for: action, tone: "error", text: messageOf(e) };
      await tick();
      focusOnError?.()?.focus();
    } finally {
      busy = null;
    }
  }

  async function create(event: SubmitEvent) {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const password = take(form, "password");
    const repeat = take(form, "repeat");
    if (!(await usable("create", form, password, repeat))) return;
    void run("create", async () => {
      await vaultCreate(password, false);
      return null;
    });
  }

  function unlock(event: SubmitEvent) {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const password = take(form, "password");
    if (!password) return;
    void run(
      "unlock",
      async () => {
        await vaultUnlock(password);
        return null;
      },
      () => form.elements.namedItem("password") as HTMLInputElement,
    );
  }

  async function change(event: SubmitEvent) {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const current = take(form, "current");
    const next = take(form, "password");
    const repeat = take(form, "repeat");
    if (!(await usable("change", form, next, repeat))) return;
    void run(
      "change",
      async () => {
        await vaultChangePassword(current, next);
        changing = false;
        return "Changed the master password.";
      },
      () => form.elements.namedItem("current") as HTMLInputElement,
    );
  }

  async function replace(event: SubmitEvent) {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const password = take(form, "password");
    const repeat = take(form, "repeat");
    if (!(await usable("replace", form, password, repeat))) return;
    void run("replace", async () => {
      const kept = await vaultCreate(password, true);
      startOver?.close();
      return kept ? `Started a new vault. The old one is kept as ${kept}.` : "Started a new vault.";
    });
  }

  function cancelChange() {
    changing = false;
    forgetRating();
  }

  function openStartOver() {
    if (message?.for === "replace") message = null;
    forgetRating();
    startOver?.showModal();
  }
</script>

{#snippet strengthNote(form: NewPasswordForm, id: string)}
  <!-- Always there, so screen readers hear it change. -->
  <p class="note" class:problem={rating?.for === form && rating.strength.level === "tooWeak"} {id} aria-live="polite">
    {rating?.for === form ? rating.strength.text : ""}
  </p>
{/snippet}

{#snippet outcome(action: "create" | "unlock" | "change" | "replace", hint?: string)}
  {#if message?.for === action}
    <p class="note" class:problem={message.tone === "error"} role={message.tone === "error" ? "alert" : "status"}>
      {message.text}
    </p>
  {:else if hint}
    <p class="note">{hint}</p>
  {/if}
{/snippet}

<div class="vault">
  <header class="head">
    <!-- A nickel cartridge head, as password chambers wear on the wheel. -->
    <svg class="cartridge" viewBox="-20 -20 40 40" width="40" height="40" aria-hidden="true">
      <defs>
        <radialGradient id="vault-nickel" cx="0.38" cy="0.32" r="0.75">
          <stop offset="0" stop-color="#eef0f2" />
          <stop offset="0.55" stop-color="#c8ccd0" />
          <stop offset="1" stop-color="#9ea4aa" />
        </radialGradient>
      </defs>
      <circle r="19" fill="url(#vault-nickel)" stroke="#80868c" stroke-width="1.2" />
      <circle r="12.5" fill="#dde0e3" stroke="#8c9298" />
      <g class="glyph" transform="translate(-8.5 -8.5) scale({17 / 24})">
        {#each glyph.stroke as d, i (i)}<path {d} />{/each}
      </g>
    </svg>
    <div>
      <h2>Vault</h2>
      <p class="summary">{vaultSummary(status, settings.vaultLockMinutes)}</p>
      {#if vaultState === "unlocked"}
        <button
          type="button"
          class="button lock-now"
          disabled={busy !== null}
          onclick={() =>
            void run("lock", async () => {
              await vaultLock();
              return null;
            })}
        >
          Lock now
        </button>
        {@render outcome("replace")}
      {/if}
    </div>
  </header>

  {#if vaultState === "missing"}
    <form class="fields" onsubmit={create} aria-label="Set up the vault">
      <div class="field">
        <label for="vault-new">Master password</label>
        <div>
          <input
            id="vault-new"
            name="password"
            type="password"
            autocomplete="new-password"
            aria-describedby="vault-new-strength"
            onfocus={warmEstimator}
            oninput={(event) => rate("create", event)}
          />
          {@render strengthNote("create", "vault-new-strength")}
        </div>
      </div>
      <div class="field">
        <label for="vault-repeat">Repeat it</label>
        <input id="vault-repeat" name="repeat" type="password" autocomplete="new-password" />
      </div>
      <div class="field">
        <span class="label"></span>
        <div>
          <button type="submit" class="button" disabled={busy !== null}>
            {busy === "create" ? "Creating…" : "Create vault"}
          </button>
          {@render outcome(
            "create",
            "At least 8 characters; a few random words make a strong one. vrrl can't recover a forgotten master password, so keep it somewhere safe.",
          )}
        </div>
      </div>
    </form>
  {:else if vaultState === "locked"}
    <form class="fields" onsubmit={unlock} aria-label="Unlock the vault">
      <div class="field">
        <label for="vault-master">Master password</label>
        <div>
          <div class="with-buttons">
            <input id="vault-master" name="password" type="password" autocomplete="current-password" />
            <button type="submit" class="button" disabled={busy !== null}>
              {busy === "unlock" ? "Unlocking…" : "Unlock"}
            </button>
          </div>
          {@render outcome("unlock")}
        </div>
      </div>
    </form>
    <div class="field">
      <span class="label">Forgot it?</span>
      <div>
        <button type="button" class="button" onclick={openStartOver}>Start a new vault…</button>
        {@render outcome("replace", "An empty vault, with a new master password. The old file is kept, never deleted.")}
      </div>
    </div>
  {:else if vaultState === "unreadable"}
    <div class="field">
      <span class="label">Start over</span>
      <div>
        <button type="button" class="button" onclick={openStartOver}>Start a new vault…</button>
        {@render outcome("replace", "The file that can't be read is kept beside the new one.")}
      </div>
    </div>
  {:else}
    <div class="field">
      <span class="label">Master password</span>
      <div>
        {#if changing}
          <form class="fields nested" onsubmit={change} aria-label="Change the master password">
            <div class="field">
              <label for="vault-current">Current</label>
              <input id="vault-current" name="current" type="password" autocomplete="current-password" />
            </div>
            <div class="field">
              <label for="vault-next">New</label>
              <div>
                <input
                  id="vault-next"
                  name="password"
                  type="password"
                  autocomplete="new-password"
                  aria-describedby="vault-next-strength"
                  onfocus={warmEstimator}
                  oninput={(event) => rate("change", event)}
                />
                {@render strengthNote("change", "vault-next-strength")}
              </div>
            </div>
            <div class="field">
              <label for="vault-next-repeat">Repeat it</label>
              <input id="vault-next-repeat" name="repeat" type="password" autocomplete="new-password" />
            </div>
            <div class="field">
              <span class="label"></span>
              <div>
                <div class="with-buttons">
                  <button type="submit" class="button" disabled={busy !== null}>
                    {busy === "change" ? "Changing…" : "Change master password"}
                  </button>
                  <button type="button" class="button quiet" onclick={cancelChange}>Cancel</button>
                </div>
                {@render outcome("change")}
              </div>
            </div>
          </form>
        {:else}
          <button
            type="button"
            class="button"
            onclick={async () => {
              changing = true;
              if (message?.for === "change") message = null;
              await tick();
              document.getElementById("vault-current")?.focus();
            }}
          >
            Change master password…
          </button>
          {@render outcome("change")}
        {/if}
      </div>
    </div>
  {/if}

  <div class="fields timers">
    <div class="field">
      <label for="field-vaultLockMinutes">Lock after</label>
      <div>
        <span class="amount">
          <input
            id="field-vaultLockMinutes"
            type="number"
            min={LOCK_MINUTES.min}
            max={LOCK_MINUTES.max}
            step="1"
            bind:value={settings.vaultLockMinutes}
            onblur={() => ontouch("vaultLockMinutes")}
            aria-invalid={problem("vaultLockMinutes") ? "true" : undefined}
            aria-describedby="field-vaultLockMinutes-note"
          />
          minutes without use
        </span>
        {#if problem("vaultLockMinutes")}
          <p class="note problem" id="field-vaultLockMinutes-note">{problem("vaultLockMinutes")}</p>
        {/if}
      </div>
    </div>
    <div class="field">
      <label for="field-clipboardClearSeconds">Clear after</label>
      <div>
        <span class="amount">
          <input
            id="field-clipboardClearSeconds"
            type="number"
            min={CLEAR_SECONDS.min}
            max={CLEAR_SECONDS.max}
            step="1"
            bind:value={settings.clipboardClearSeconds}
            onblur={() => ontouch("clipboardClearSeconds")}
            aria-invalid={problem("clipboardClearSeconds") ? "true" : undefined}
            aria-describedby="field-clipboardClearSeconds-note"
          />
          seconds on the clipboard
        </span>
        <p class="note" class:problem={!!problem("clipboardClearSeconds")} id="field-clipboardClearSeconds-note">
          {problem("clipboardClearSeconds") ??
            "A copied password leaves the clipboard then, unless you've copied something else since."}
        </p>
      </div>
    </div>
    <div class="field">
      <span class="label">Vault file</span>
      <div>
        <p class="static path">{status.path}</p>
        <p class="note">Encrypted with your master password. The items in config.json say which password is which.</p>
      </div>
    </div>
  </div>
</div>

<dialog bind:this={startOver} aria-labelledby="start-over-title">
  <form onsubmit={replace}>
    <h2 id="start-over-title">Start a new vault?</h2>
    <p>
      The passwords in the current vault can't be read without its master password. vrrl keeps its file beside the
      new one, so you can go back to it if you remember. Your password items stay, without their passwords.
    </p>
    <div class="fields dialog-fields">
      <div class="field">
        <label for="vault-replace">New master password</label>
        <div>
          <input
            id="vault-replace"
            name="password"
            type="password"
            autocomplete="new-password"
            aria-describedby="vault-replace-strength"
            onfocus={warmEstimator}
            oninput={(event) => rate("replace", event)}
          />
          {@render strengthNote("replace", "vault-replace-strength")}
        </div>
      </div>
      <div class="field">
        <label for="vault-replace-repeat">Repeat it</label>
        <input id="vault-replace-repeat" name="repeat" type="password" autocomplete="new-password" />
      </div>
    </div>
    {#if message?.for === "replace" && message.tone === "error"}
      <p class="note problem" role="alert">{message.text}</p>
    {/if}
    <div class="dialog-actions">
      <button type="button" class="button quiet" onclick={() => startOver?.close()}>Keep the current vault</button>
      <button type="submit" class="button" disabled={busy !== null}>
        {busy === "replace" ? "Starting…" : "Start a new vault"}
      </button>
    </div>
  </form>
</dialog>

<style>
  .vault {
    display: flex;
    flex-direction: column;
    gap: 28px;
    max-width: 680px;
    --label-column: 128px;
  }

  .head {
    display: flex;
    align-items: flex-start;
    gap: 14px;
  }

  .cartridge {
    flex: none;
    margin-top: 2px;
  }

  .glyph {
    fill: none;
    stroke: #1f2327;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  h2 {
    font-size: 24px;
    line-height: 30px;
    font-weight: 600;
    font-stretch: 108%;
  }

  .summary {
    margin-top: 2px;
    max-width: 60ch;
    color: var(--ink-muted);
  }

  .lock-now {
    margin-top: 12px;
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .fields.nested {
    --label-column: 72px;
  }

  .timers {
    padding-top: 24px;
    border-top: 1px solid var(--rule);
  }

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

  .fields input[type="password"] {
    max-width: 320px;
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

  .static {
    padding-top: 6px;
  }

  .path {
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  dialog {
    max-width: 480px;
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
    font-stretch: 100%;
  }

  dialog p {
    margin-top: 8px;
    color: var(--ink-muted);
  }

  .dialog-fields {
    margin-top: 16px;
    --label-column: 152px;
  }

  .dialog-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 20px;
  }
</style>
