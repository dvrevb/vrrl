<script module lang="ts">
  let nextUid = 0;
</script>

<script lang="ts">
  // One revolver cylinder, seen down its axis. Materials carry meaning:
  // brass cartridges run something, nickel ones hold a secret (passwords),
  // and a bare bore is an empty chamber.
  import { untrack } from "svelte";
  import { Tween, prefersReducedMotion } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import type { Item } from "../shared/types";
  import { iconImageFor } from "../shared/appIcons.svelte";
  import {
    ROOT_RADIUS,
    chamberLayout,
    cylinderOutline,
    isPaged,
    itemIndexAt,
    slotAngle,
  } from "./geometry";
  import { GLYPHS, glyphFor, initialOf, type Glyph } from "./icons";
  import type { Level } from "./intent";
  import { CATCH_BACK_MS, CATCH_DEG, CATCH_OUT_MS, REEL_MS, REEL_TURNS, reelProgress } from "./reel";

  interface Props {
    level: Level;
    depth: number;
    /** The chamber aimed at in this cylinder, if any. */
    aimedSlot: number | null;
    /** The pointer or keyboard rests on this cylinder's hub. */
    hubAimed: boolean;
    /** The chamber that opened the next cylinder, if any. */
    openSlot: number | null;
    /** The aimed item waits to be chosen again, by a click or a key press. */
    confirm?: "click" | "key" | null;
    /** Shown under an aimed password's name while it can't be copied ("Locked"). */
    vaultNote?: string | null;
    /** Bumped to flick the cylinder round (the easter egg, reel.ts). */
    reel?: number;
  }

  let { level, depth, aimedSlot, hubAimed, openSlot, confirm = null, vaultNote = null, reel = 0 }: Props =
    $props();

  const uid = `cyl${nextUid++}`;
  const TAU = Math.PI * 2;
  const DEG = 180 / Math.PI;

  const radius = $derived(level.radius);
  const scale = $derived(radius / ROOT_RADIUS);
  const halo = $derived(radius * 1.25);
  const layout = $derived(chamberLayout(radius, level.chambers));
  const outline = $derived(cylinderOutline(radius, level.chambers));
  const items = $derived(level.group.children);
  const paged = $derived(isPaged(items.length, level.chambers));

  interface Chamber {
    slot: number;
    x: number;
    y: number;
    angle: number;
    item: Item | null;
    glyph: Glyph | null;
    /** The app's or website's own icon, once loaded. */
    image: string | null;
  }

  const chambers = $derived.by((): Chamber[] =>
    Array.from({ length: level.chambers }, (_, slot) => {
      const angle = slotAngle(slot, level.chambers);
      const index = itemIndexAt(slot, level.offset, items.length, level.chambers);
      const item = index === null ? null : (items[index] ?? null);
      return {
        slot,
        angle,
        x: Math.cos(angle) * layout.ring,
        y: Math.sin(angle) * layout.ring,
        item,
        glyph: item ? glyphFor(item) : null,
        image: item ? iconImageFor(item) : null,
      };
    }),
  );

  const aimedItem = $derived(aimedSlot === null ? null : (chambers[aimedSlot]?.item ?? null));

  /** Index marks around the hub of a cylinder that turns: lit ones are in view. */
  const pips = $derived.by(() => {
    if (!paged) return [];
    const count = Math.min(items.length, 48);
    const r = (layout.ring - layout.bore + level.hubRadius) / 2;
    return Array.from({ length: count }, (_, i) => {
      const a = -Math.PI / 2 + (i * TAU) / count;
      const shown = ((i - level.offset) % items.length + items.length) % items.length < level.chambers;
      return { x: Math.cos(a) * r, y: Math.sin(a) * r, shown };
    });
  });

  // Turning a paged cylinder: draw it one chamber back, then let it index forward.
  const spin = new Tween(0, { duration: 150, easing: cubicOut });
  let seenSpin = untrack(() => level.spinSeq);
  $effect(() => {
    const seq = level.spinSeq;
    if (seq === seenSpin) return;
    seenSpin = seq;
    if (prefersReducedMotion.current) return;
    const step = 360 / level.chambers;
    void spin.set(level.spinDir * step, { duration: 0 }).then(() => {
      spin.target = 0;
    });
  });

  // Flicked round: whole turns slowing under the bolt's drag, a small
  // overshoot as the bolt catches it, then back to rest where it started.
  const flick = new Tween(0);
  let seenReel = untrack(() => reel);
  $effect(() => {
    const seq = reel;
    if (seq === seenReel) return;
    seenReel = seq;
    if (prefersReducedMotion.current) return;
    const turns = 360 * REEL_TURNS;
    void flick
      .set(0, { duration: 0 })
      .then(() => flick.set(turns, { duration: REEL_MS, easing: reelProgress }))
      .then(() => flick.set(turns + CATCH_DEG, { duration: CATCH_OUT_MS }))
      .then(() => flick.set(turns, { duration: CATCH_BACK_MS, easing: cubicOut }))
      .then(() => flick.set(0, { duration: 0 }));
  });
</script>

<div
  class="cylinder"
  class:sub={depth > 0}
  style:left="{level.center.x - halo}px"
  style:top="{level.center.y - halo}px"
  style:width="{halo * 2}px"
  style:height="{halo * 2}px"
  aria-hidden="true"
>
  <svg viewBox="{-halo} {-halo} {halo * 2} {halo * 2}" width={halo * 2} height={halo * 2}>
    <defs>
      <!-- A tight shadow past the rim keeps the edge legible on light and busy backgrounds. -->
      <radialGradient id="{uid}-halo">
        <stop offset="0.76" stop-color="#000" stop-opacity="0.4" />
        <stop offset="0.84" stop-color="#000" stop-opacity="0.22" />
        <stop offset="1" stop-color="#000" stop-opacity="0" />
      </radialGradient>
      <radialGradient id="{uid}-steel" cx="0.38" cy="0.32" r="0.8">
        <stop offset="0" stop-color="#34475D" />
        <stop offset="0.55" stop-color="#263445" />
        <stop offset="1" stop-color="#1A2430" />
      </radialGradient>
      <radialGradient id="{uid}-brass" cx="0.38" cy="0.32" r="0.75">
        <stop offset="0" stop-color="#E2C274" />
        <stop offset="0.55" stop-color="#C29A48" />
        <stop offset="1" stop-color="#9A7631" />
      </radialGradient>
      <radialGradient id="{uid}-nickel" cx="0.38" cy="0.32" r="0.75">
        <stop offset="0" stop-color="#EEF0F2" />
        <stop offset="0.55" stop-color="#C8CCD0" />
        <stop offset="1" stop-color="#9EA4AA" />
      </radialGradient>
    </defs>

    <circle r={halo} fill="url(#{uid}-halo)" />

    <g transform="rotate({spin.current + flick.current})">
      <path class="body" d={outline} fill="url(#{uid}-steel)" />

      {#each chambers as c (c.slot)}
        <g transform="translate({c.x} {c.y})">
          <circle class="bore" r={layout.bore} />
          {#if c.item}
            {@const nickel = c.item.type === "password"}
            <g class:nickel>
              <circle class="head" r={layout.head} fill="url(#{uid}-{nickel ? 'nickel' : 'brass'})" />
              {#if c.image && c.item.type === "app"}
                <!-- An app's own icon reads at a glance: it covers the primer, inside the brass rim. -->
                {@const size = layout.head * 1.25}
                <image href={c.image} x={-size / 2} y={-size / 2} width={size} height={size} />
              {:else}
                <circle class="primer" r={layout.primer} />
                {#if c.image}
                  <!--
                    A site's icon is struck into the primer, as a glyph is: favicons are
                    drawn for 16–32 px and blur when blown up to the head's size.
                  -->
                  {@const size = layout.primer * 1.3}
                  <image href={c.image} x={-size / 2} y={-size / 2} width={size} height={size} />
                {:else if c.glyph}
                  {@const size = layout.primer * 1.4}
                  <g
                    class="glyph"
                    transform="translate({-size / 2} {-size / 2}) scale({size / 24})"
                  >
                    {#each c.glyph.stroke as d, i (i)}<path {d} />{/each}
                    {#each c.glyph.fill ?? [] as d, i (i)}<path class="filled" {d} />{/each}
                  </g>
                {:else}
                  <text class="initial" font-size={layout.primer * 1.1}>{initialOf(c.item.label)}</text>
                {/if}
              {/if}
            </g>
            {#if c.item.type === "group"}
              {@const out = (layout.ring + layout.bore + radius) / 2 - layout.ring}
              {@const k = radius * 0.032}
              <path
                class="opens"
                transform="rotate({c.angle * DEG}) translate({out} 0)"
                d="M{k * 1.1} 0L{-k * 0.7} {-k * 0.6}L{-k * 0.7} {k * 0.6}Z"
              />
            {/if}
          {:else}
            <circle class="cone" r={layout.bore * 0.6} />
          {/if}
        </g>
      {/each}
    </g>

    {#each chambers as c (c.slot)}
      {#if c.slot === aimedSlot}
        <circle class="aim-glow" cx={c.x} cy={c.y} r={layout.bore + radius * 0.03} />
        <circle class="aim" cx={c.x} cy={c.y} r={layout.bore + radius * 0.022} />
      {:else if c.slot === openSlot}
        <circle class="path" cx={c.x} cy={c.y} r={layout.bore + radius * 0.022} />
      {/if}
    {/each}

    <circle class="hub" class:aimed={hubAimed && depth === 0} r={level.hubRadius} />
    <circle class="hub-ring" r={level.hubRadius - 4 * scale} />
    {#each pips as pip, i (i)}
      <circle class="pip" class:shown={pip.shown} cx={pip.x} cy={pip.y} r={1.5 * scale} />
    {/each}
  </svg>

  <div class="hub-text" style:width="{level.hubRadius * 1.7}px">
    {#if aimedItem && confirm}
      <!-- Asked as a question: choosing it again is the yes. -->
      <span class="label">{aimedItem.label.trim()}?</span>
      <span class="caption confirm">{confirm === "key" ? "Press again" : "Click again"}</span>
    {:else if aimedItem?.type === "password" && vaultNote}
      <span class="label">{aimedItem.label}</span>
      <span class="caption muted">{vaultNote}</span>
    {:else if aimedItem}
      <span class="label">{aimedItem.label}</span>
    {:else if depth === 0}
      {@const gear = GLYPHS.gear!}
      <svg class="gear" viewBox="0 0 24 24" width="22" height="22">
        {#each gear.stroke as d, i (i)}<path {d} />{/each}
      </svg>
      {#if hubAimed}<span class="caption">Settings</span>{/if}
    {:else}
      <span class="label group-name">{level.group.label}</span>
    {/if}
  </div>
</div>

<style>
  .cylinder {
    position: absolute;
    pointer-events: none;
    animation: spin-in 260ms cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }

  .cylinder.sub {
    animation-duration: 200ms;
  }

  @keyframes spin-in {
    0% {
      transform: rotate(-75deg) scale(0.9);
      opacity: 0;
    }
    /* Overshoot by a hair, then settle: the cylinder locking into place. */
    75% {
      transform: rotate(2.5deg) scale(1);
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }

  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .cylinder,
    .cylinder.sub {
      animation: fade-in 120ms ease-out both;
    }
  }

  svg {
    display: block;
    overflow: visible;
  }

  .body {
    stroke: #5b7184;
    stroke-width: 1.5;
  }

  .bore {
    fill: #000;
    stroke: #5b7184;
    stroke-opacity: 0.55;
    stroke-width: 1;
  }

  .cone {
    fill: none;
    stroke: #5b7184;
    stroke-opacity: 0.3;
    stroke-width: 1;
  }

  .head {
    stroke: #7d5f26;
    stroke-width: 1.2;
  }

  .primer {
    fill: #d6b465;
    stroke: #8a6a2c;
    stroke-width: 1;
  }

  .nickel .head {
    stroke: #80868c;
  }

  .nickel .primer {
    fill: #dde0e3;
    stroke: #8c9298;
  }

  .glyph {
    fill: none;
    stroke: #2b2210;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .glyph .filled {
    fill: #2b2210;
    stroke: none;
  }

  .nickel .glyph {
    stroke: #1f2327;
  }

  .nickel .glyph .filled {
    fill: #1f2327;
  }

  .initial {
    fill: #2b2210;
    font-family: "Encode Sans Variable", system-ui, sans-serif;
    font-weight: 650;
    text-anchor: middle;
    dominant-baseline: central;
  }

  .nickel .initial {
    fill: #1f2327;
  }

  /* Engraved on the rim outward of a group's chamber: this one opens a wheel. */
  .opens {
    fill: #8da2b5;
  }

  .aim {
    fill: none;
    stroke: #e4cb8a;
    stroke-width: 2.5;
  }

  .aim-glow {
    fill: none;
    stroke: #e4cb8a;
    stroke-opacity: 0.25;
    stroke-width: 7;
  }

  .path {
    fill: none;
    stroke: #e4cb8a;
    stroke-opacity: 0.55;
    stroke-width: 1.5;
  }

  .hub {
    fill: #1b2531;
    stroke: #5b7184;
    stroke-width: 1.5;
  }

  .hub.aimed {
    stroke: #e4cb8a;
  }

  .hub-ring {
    fill: none;
    stroke: #5b7184;
    stroke-opacity: 0.4;
    stroke-width: 1;
  }

  .pip {
    fill: #5b7184;
  }

  .pip.shown {
    fill: #e4cb8a;
  }

  .hub-text {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    color: #e4cb8a;
    font-family: "Encode Sans Variable", system-ui, sans-serif;
    font-size: 15px;
    line-height: 20px;
    font-weight: 500;
    text-align: center;
  }

  .sub .hub-text {
    font-size: 13px;
    line-height: 16px;
  }

  .label {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: break-word;
  }

  .group-name {
    color: #c9b88d;
  }

  .gear {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
  }

  .caption {
    font-size: 12px;
    line-height: 14px;
  }

  /* Muted against the name, so the name still says what will happen. */
  .confirm,
  .muted {
    color: #c9b88d;
  }
</style>
