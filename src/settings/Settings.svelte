<script lang="ts">
  // Milestone 1 placeholder. It shows what vrrl detected about this platform,
  // which is what the Linux overlay spike needs to report.
  import { getPlatformInfo } from "../shared/api";

  const info = getPlatformInfo();
</script>

<main>
  <h1>vrrl settings</h1>
  {#await info}
    <p>Reading platform details…</p>
  {:then p}
    <dl>
      <dt>System</dt>
      <dd>{p.os}{p.session ? ` (${p.session})` : ""}</dd>
      <dt>Wheel shortcut</dt>
      <dd>
        {#if p.hotkeyMode === "native"}
          {p.hotkey ?? "Not bound"}
        {:else if p.hotkeyMode === "portal"}
          Set through your desktop's shortcut settings{p.hotkey
            ? ` (now ${p.hotkey})`
            : ""}
        {:else}
          Bind <code>vrrl --open</code> to a shortcut in your desktop settings
        {/if}
      </dd>
      <dt>Opens at the cursor</dt>
      <dd>{p.features.cursorPosition ? "Yes" : "No, at the pointer after it moves"}</dd>
      <dt>Returns focus on close</dt>
      <dd>{p.features.focusRestore ? "Yes" : "Left to the desktop"}</dd>
    </dl>
  {:catch err}
    <p>Couldn't read platform details: {String(err)}</p>
  {/await}
</main>

<style>
  :global(body) {
    margin: 0;
    font: 14px/20px system-ui, sans-serif;
    color: #1d232b;
    background: #f3f4f5;
  }

  @media (prefers-color-scheme: dark) {
    :global(body) {
      color: #e6e8ea;
      background: #1b2129;
    }
  }

  main {
    padding: 24px 28px;
    max-width: 60ch;
  }

  h1 {
    font-size: 20px;
    line-height: 28px;
    margin: 0 0 16px;
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 8px 20px;
    margin: 0;
  }

  dt {
    font-weight: 600;
  }

  dd {
    margin: 0;
  }
</style>
