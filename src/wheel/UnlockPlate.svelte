<script lang="ts">
  // Asks for the master password when a locked password chamber is chosen.
  // A steel plate hung off the cylinder: the same blued steel, rim and
  // straw as the wheel, with the field sunk into it like a bore. Without a
  // vault, it points to Settings instead.
  import { onMount } from "svelte";
  import { PLATE_WIDTH, type PlatePlacement } from "./unlock";

  interface Props {
    placement: PlatePlacement;
    /** The password item's name. */
    label: string;
    /** There's no vault yet. */
    missing: boolean;
    /** Unlocking is under way. */
    busy: boolean;
    error: string | null;
    onsubmit: (password: string) => void;
    onsetup: () => void;
  }

  let { placement, label, missing, busy, error, onsubmit, onsetup }: Props = $props();

  let input: HTMLInputElement | undefined = $state();
  let button: HTMLButtonElement | undefined = $state();

  onMount(() => (missing ? button : input)?.focus());

  // A wrong password: start over in an empty field.
  $effect(() => {
    if (error && input) {
      input.value = "";
      input.focus();
    }
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!input || busy || input.value === "") return;
    const password = input.value;
    // The field doesn't keep it once it's on its way.
    input.value = "";
    onsubmit(password);
  }
</script>

{#snippet padlock()}
  <svg class="padlock" viewBox="0 0 24 24" width="14" height="14" aria-hidden="true">
    <path d="M6 11h12v9H6z" /><path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3" />
  </svg>
{/snippet}

<div
  class="plate"
  class:above={placement.above}
  style:left="{placement.x}px"
  style:top="{placement.y}px"
  style:width="{PLATE_WIDTH}px"
>
  {#if missing}
    <p class="title">{@render padlock()} No vault yet</p>
    <p class="hint">Passwords are kept in a vault, which you set up in Settings.</p>
    <button type="button" class="setup" bind:this={button} onclick={onsetup}>Set up the vault</button>
  {:else}
    <form onsubmit={submit} aria-label="Unlock the vault">
      <label class="title" for="master-password">{@render padlock()} Master password</label>
      <input
        id="master-password"
        type="password"
        bind:this={input}
        disabled={busy}
        autocomplete="off"
        spellcheck="false"
        aria-invalid={error ? "true" : undefined}
        aria-describedby="master-password-hint"
      />
      <p class="hint" class:error id="master-password-hint" aria-live="polite">
        {#if busy}
          Unlocking…
        {:else if error}
          {error}
        {:else}
          Press Enter to unlock and copy {label.trim()}.
        {/if}
      </p>
    </form>
  {/if}
</div>

<style>
  .plate {
    position: absolute;
    box-sizing: border-box;
    padding: 10px 12px 11px;
    border: 1.5px solid #5b7184;
    border-radius: 6px;
    /* The cylinder's blued steel, lit from the same corner. */
    background: radial-gradient(130% 170% at 30% 0%, #34475d 0%, #263445 55%, #1a2430 100%);
    /* Its halo's job: a clear edge over any wallpaper. */
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.35),
      0 8px 22px rgba(0, 0, 0, 0.45);
    color: #e4cb8a;
    font-family: "Encode Sans Variable", system-ui, sans-serif;
    font-size: 15px;
    line-height: 20px;
    pointer-events: auto;
    animation: hang 140ms ease-out both;
  }

  .plate.above {
    animation-name: rise;
  }

  @keyframes hang {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .plate,
    .plate.above {
      animation-name: fade;
    }

    @keyframes fade {
      from {
        opacity: 0;
      }
    }
  }

  p,
  form {
    margin: 0;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    line-height: 16px;
    font-weight: 500;
    color: #c9b88d;
  }

  /* Nickel: what holds a secret, as on the password cartridges. */
  .padlock {
    flex: none;
    fill: none;
    stroke: #c8ccd0;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  input {
    display: block;
    box-sizing: border-box;
    width: 100%;
    height: 34px;
    margin-top: 6px;
    padding: 4px 10px;
    border: 1px solid #5b7184;
    border-radius: 3px;
    /* Sunk into the plate like a bore. */
    background: #000;
    color: #e4cb8a;
    caret-color: #e4cb8a;
    font: inherit;
    letter-spacing: 0.12em;
    outline: none;
    user-select: text;
    -webkit-user-select: text;
  }

  /* The aim ring's straw marks where typing goes. */
  input:focus-visible {
    border-color: #e4cb8a;
    box-shadow: 0 0 0 1.5px #e4cb8a;
  }

  input:disabled {
    opacity: 0.6;
  }

  input[aria-invalid="true"] {
    border-color: #ef9c84;
  }

  .hint {
    margin-top: 6px;
    font-size: 12px;
    line-height: 16px;
    color: #c9b88d;
    overflow-wrap: break-word;
  }

  .hint.error {
    color: #ef9c84;
  }

  .setup {
    margin-top: 10px;
    min-height: 30px;
    padding: 4px 12px;
    border: 1px solid #e4cb8a;
    border-radius: 4px;
    background: transparent;
    color: #e4cb8a;
    font: inherit;
    font-size: 13px;
    font-weight: 550;
    cursor: pointer;
  }

  .setup:hover {
    background: rgba(228, 203, 138, 0.12);
  }

  .setup:focus-visible {
    outline: 2px solid #e4cb8a;
    outline-offset: 2px;
  }
</style>
