<script lang="ts">
  // Milestone 1 placeholder: a plain cylinder drawn where the wheel will open.
  // The real cylinder, chambers and motion arrive in milestone 2.
  import { onMount } from "svelte";
  import { hideWheel, onWheelClose, onWheelOpen } from "../shared/api";
  import type { Point } from "../shared/types";
  import {
    POINTER_WAIT_MS,
    resolvePlacement,
    type Placement,
  } from "./placement";

  const RADIUS = 110;
  const CHAMBERS = 8;

  let placement = $state<Placement | null>(null);
  let pending: { cursor: Point | null; openedAt: number } | null = null;
  let waitTimer: ReturnType<typeof setTimeout> | undefined;

  function place(pointer: Point | null) {
    if (!pending) return;
    const result = resolvePlacement({
      cursor: pending.cursor,
      pointer,
      elapsedMs: performance.now() - pending.openedAt,
      viewport: { width: window.innerWidth, height: window.innerHeight },
    });
    if (!result) return;
    placement = result;
    pending = null;
    clearTimeout(waitTimer);
  }

  function reset() {
    placement = null;
    pending = null;
    clearTimeout(waitTimer);
  }

  function close(restoreFocus: boolean) {
    reset();
    void hideWheel(restoreFocus);
  }

  function onPointer(event: PointerEvent) {
    place({ x: event.clientX, y: event.clientY });
  }

  onMount(() => {
    const stops: (() => void)[] = [];
    let disposed = false;
    const keep = (stop: () => void) => {
      if (disposed) stop();
      else stops.push(stop);
    };

    void onWheelOpen((event) => {
      reset();
      pending = { cursor: event.cursor, openedAt: performance.now() };
      place(null);
      if (pending) waitTimer = setTimeout(() => place(null), POINTER_WAIT_MS);
    }).then(keep);
    void onWheelClose(reset).then(keep);

    return () => {
      disposed = true;
      stops.forEach((stop) => stop());
      clearTimeout(waitTimer);
    };
  });

  const chambers = Array.from({ length: CHAMBERS }, (_, i) => {
    const angle = (i / CHAMBERS) * 2 * Math.PI - Math.PI / 2;
    return { x: Math.cos(angle) * 68, y: Math.sin(angle) * 68 };
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") close(true);
  }}
  onpointermove={onPointer}
  onpointerover={onPointer}
/>

<div
  class="overlay"
  role="presentation"
  onpointerdown={(e) => {
    if (e.target === e.currentTarget) close(true);
  }}
>
  {#if placement}
    <svg
      class="cylinder"
      width={RADIUS * 2}
      height={RADIUS * 2}
      viewBox="{-RADIUS} {-RADIUS} {RADIUS * 2} {RADIUS * 2}"
      style:left="{placement.point.x - RADIUS}px"
      style:top="{placement.point.y - RADIUS}px"
      aria-label="vrrl wheel"
    >
      <circle r={RADIUS - 4} class="body" />
      {#each chambers as c, i (i)}
        <circle cx={c.x} cy={c.y} r="22" class="bore" />
      {/each}
      <circle r="26" class="hub" />
      {#if import.meta.env.DEV}
        <text y="4" class="debug">{placement.source}</text>
      {/if}
    </svg>
  {/if}
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: transparent;
  }

  .overlay {
    position: fixed;
    inset: 0;
  }

  .cylinder {
    position: absolute;
    overflow: visible;
  }

  .body {
    fill: #263445;
    stroke: #5b7184;
    stroke-width: 2;
  }

  .bore {
    fill: #000;
    stroke: #5b7184;
    stroke-width: 1.5;
  }

  .hub {
    fill: #263445;
    stroke: #5b7184;
    stroke-width: 1.5;
  }

  .debug {
    fill: #e4cb8a;
    font: 600 10px system-ui, sans-serif;
    text-anchor: middle;
  }
</style>
