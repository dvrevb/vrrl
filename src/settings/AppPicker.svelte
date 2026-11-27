<script lang="ts">
  // The apps the system lists, to fill in an app item. Typing narrows the
  // list; arrow keys move through it, Enter picks, Esc closes.
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import type { InstalledApp } from "../shared/types";
  import { listInstalledApps } from "../shared/api";
  import { iconImage } from "../shared/appIcons.svelte";
  import { initialOf } from "../wheel/icons";
  import { filterApps } from "./apps";
  import GlyphIcon from "./GlyphIcon.svelte";

  interface Props {
    /** What the system calls its app list, e.g. "Start menu apps". */
    title: string;
    /** The search to start with. */
    search?: string;
    onpick: (app: InstalledApp) => void;
    onclose: () => void;
  }

  let { title, search = "", onpick, onclose }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let apps = $state.raw<InstalledApp[] | null>(null);
  let failure = $state<string | null>(null);
  let query = $state("");
  let active = $state(0);
  /** Rows that came into view: only their icons are fetched. */
  const seen = new SvelteSet<string>();

  const shown = $derived(apps ? filterApps(apps, query) : []);

  onMount(() => {
    query = search;
    dialog?.showModal();
    listInstalledApps().then(
      (list) => (apps = list),
      (e: unknown) => (failure = typeof e === "string" ? e : "vrrl couldn't list the installed apps."),
    );
    return () => observer?.disconnect();
  });

  let observer: IntersectionObserver | undefined;

  /** Note when a row scrolls into view (or near it). */
  function watch(node: HTMLElement, path: string) {
    observer ??= new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          const target = entry.target as HTMLElement;
          seen.add(target.dataset.path ?? "");
          observer?.unobserve(target);
        }
      },
      { rootMargin: "120px" },
    );
    node.dataset.path = path;
    observer.observe(node);
    return { destroy: () => observer?.unobserve(node) };
  }

  function optionId(index: number) {
    return `app-option-${index}`;
  }

  function move(delta: number) {
    if (shown.length === 0) return;
    active = Math.min(Math.max(active + delta, 0), shown.length - 1);
    document.getElementById(optionId(active))?.scrollIntoView({ block: "nearest" });
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      move(event.key === "ArrowDown" ? 1 : -1);
    } else if (event.key === "PageDown" || event.key === "PageUp") {
      event.preventDefault();
      move(event.key === "PageDown" ? 8 : -8);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const app = shown[active];
      if (app) pick(app);
    }
  }

  function pick(app: InstalledApp) {
    onpick(app);
    dialog?.close();
  }
</script>

<dialog bind:this={dialog} class="app-picker" aria-labelledby="app-picker-title" {onclose}>
  <h2 id="app-picker-title">{title}</h2>
  <input
    type="text"
    role="combobox"
    aria-expanded="true"
    aria-controls="app-list"
    aria-autocomplete="list"
    aria-activedescendant={shown[active] ? optionId(active) : undefined}
    aria-label="Search apps"
    placeholder="Search"
    autocomplete="off"
    spellcheck="false"
    bind:value={query}
    oninput={() => (active = 0)}
    {onkeydown}
  />

  {#if failure}
    <p class="note problem">{failure} Use Browse… to choose the app's file instead.</p>
  {:else if !apps}
    <p class="note">Looking for apps…</p>
  {:else if shown.length === 0}
    <p class="note">No app's name has “{query.trim()}” in it.</p>
  {:else}
    <ul id="app-list" role="listbox" aria-label={title}>
      {#each shown as app, i (app.path)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the search field above handles the keys for the whole list) -->
        <li
          id={optionId(i)}
          role="option"
          aria-selected={i === active}
          class:active={i === active}
          use:watch={app.path}
          onpointermove={() => (active = i)}
          onclick={() => pick(app)}
        >
          <GlyphIcon glyph={null} image={seen.has(app.path) ? iconImage(app.path) : null} initial={initialOf(app.name)} size={24} />
          <span class="name">{app.name}</span>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="actions">
    <button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button>
  </div>
</dialog>

<style>
  .app-picker {
    width: min(440px, calc(100vw - 48px));
    max-height: min(560px, calc(100vh - 48px));
    padding: 20px 22px;
    border: 1px solid var(--rule);
    border-radius: 8px;
    background: var(--pane);
    color: var(--ink);
  }

  .app-picker[open] {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .app-picker::backdrop {
    background: rgba(8, 12, 18, 0.45);
  }

  h2 {
    font-size: 18px;
    line-height: 24px;
    font-weight: 600;
  }

  ul {
    flex: 1;
    min-height: 0;
    margin: 0 -8px;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    padding: 4px 8px;
    border-radius: 4px;
    cursor: pointer;
  }

  li.active {
    background: var(--selected);
  }

  /* A letter stands in for a missing icon; it shouldn't outweigh real ones. */
  li :global(.glyph-icon) {
    color: var(--ink-muted);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
