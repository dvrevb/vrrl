<script lang="ts">
  // Pick one of the wheel's built-in glyphs, or let the wheel choose by kind
  // (an app's or a website's own icon, for those).
  import type { Item } from "../shared/types";
  import { iconImageFor } from "../shared/appIcons.svelte";
  import { GLYPHS, glyphFor, initialOf } from "../wheel/icons";
  import GlyphIcon from "./GlyphIcon.svelte";

  interface Props {
    item: Item;
  }

  let { item }: Props = $props();

  let open = $state(false);

  const names = Object.keys(GLYPHS).filter((name) => name !== "gear");
  const automatic = $derived(glyphFor({ ...item, icon: undefined } as Item));
  const automaticImage = $derived(iconImageFor({ ...item, icon: undefined } as Item));
  const current = $derived(glyphFor(item));
  const currentImage = $derived(iconImageFor(item));
  const initial = $derived(initialOf(item.label));
  const automaticName = $derived(
    item.type === "app" ? "The app's own icon"
    : item.type === "website" && automaticImage ? "The site's own icon"
    : automatic ? "Chosen by kind"
    : "First letter of the name",
  );

  /** `playPause` reads as "Play pause". */
  const human = (name: string) => {
    const words = name.replace(/([A-Z])/g, " $1").toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
  };

  function choose(name: string | undefined) {
    if (name === undefined) delete item.icon;
    else item.icon = name;
  }
</script>

<div class="icon-picker">
  <div class="current">
    <span class="swatch"><GlyphIcon glyph={current} image={currentImage} {initial} size={20} /></span>
    <span>{item.icon && GLYPHS[item.icon] ? human(item.icon) : automaticName}</span>
    <button type="button" class="button quiet" aria-expanded={open} onclick={() => (open = !open)}>
      {open ? "Done" : "Change icon"}
    </button>
  </div>
  {#if open}
    <div class="grid" role="radiogroup" aria-label="Icon">
      <label class="option" title={automaticName}>
        <input type="radio" name="icon-{item.id}" checked={!item.icon} onchange={() => choose(undefined)} />
        <span class="face"><GlyphIcon glyph={automatic} image={automaticImage} {initial} size={20} /></span>
        <span class="visually-hidden">{automaticName}</span>
      </label>
      {#each names as name (name)}
        <label class="option" title={human(name)}>
          <input type="radio" name="icon-{item.id}" checked={item.icon === name} onchange={() => choose(name)} />
          <span class="face"><GlyphIcon glyph={GLYPHS[name] ?? null} size={20} /></span>
          <span class="visually-hidden">{human(name)}</span>
        </label>
      {/each}
    </div>
  {/if}
</div>

<style>
  .current {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 32px;
  }

  .swatch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--rule);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, 36px);
    gap: 4px;
    margin-top: 8px;
  }

  .option {
    position: relative;
    width: 36px;
    height: 36px;
    cursor: pointer;
  }

  .option input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }

  .face {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: 4px;
    pointer-events: none;
  }

  .option:hover .face {
    background: var(--hover);
  }

  .option input:checked + .face {
    background: var(--selected);
    box-shadow: inset 0 0 0 1px var(--brass-edge);
  }

  .option input:focus-visible + .face {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
</style>
