<script lang="ts">
  // A wheel glyph drawn at a small size in the current text colour, an app's
  // own icon, or the label's initial when there's neither.
  import type { Glyph } from "../wheel/icons";

  interface Props {
    glyph: Glyph | null;
    /** An app's own icon; it wins over the glyph. */
    image?: string | null;
    initial?: string;
    size?: number;
  }

  let { glyph, image = null, initial = "", size = 16 }: Props = $props();
</script>

<svg class="glyph-icon" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  {#if image}
    <image href={image} x="0" y="0" width="24" height="24" />
  {:else if glyph}
    {#each glyph.stroke as d, i (i)}<path {d} />{/each}
    {#each glyph.fill ?? [] as d, i (i)}<path class="filled" {d} />{/each}
  {:else}
    <text x="12" y="12.5">{initial}</text>
  {/if}
</svg>

<style>
  .glyph-icon {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .filled {
    fill: currentColor;
    stroke: none;
  }

  text {
    fill: currentColor;
    stroke: none;
    font-size: 15px;
    font-weight: 650;
    text-anchor: middle;
    dominant-baseline: central;
  }
</style>
