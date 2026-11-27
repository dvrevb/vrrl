<script lang="ts">
  // The wheel overlay: a chain of cylinders opened from the root at the
  // cursor. The decisions live in intent.ts; this component feeds it input
  // and carries out its effects.
  import { onMount } from "svelte";
  import {
    execute,
    getTree,
    hideWheel,
    inTauri,
    onTreeChanged,
    onWheelClose,
    onWheelOpen,
    openSettings,
  } from "../shared/api";
  import type { GroupItem, Point } from "../shared/types";
  import { preloadIcons } from "../shared/appIcons.svelte";
  import Cylinder from "./Cylinder.svelte";
  import {
    type Effect,
    type Intent,
    aimedItem,
    click,
    handlesKey,
    key,
    openWheel,
    pointerMove,
    scrollWheel,
    tick,
  } from "./intent";
  import { POINTER_WAIT_MS, resolvePlacement } from "./placement";
  import { readPreviewScript } from "./preview";

  let tree: GroupItem | null = null;
  let intent = $state<Intent | null>(null);
  let pending: { cursor: Point | null; openedAt: number } | null = null;
  let waitTimer: ReturnType<typeof setTimeout> | undefined;
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;

  const announcement = $derived.by(() => {
    const label = intent ? (aimedItem(intent)?.label ?? "") : "";
    return label && intent?.armed ? `${label}. Choose it again to confirm.` : label;
  });

  /** Use `root` from now on, and fetch its app icons before the wheel opens. */
  function setTree(root: GroupItem) {
    tree = root;
    preloadIcons(root);
  }

  function viewport() {
    return { width: window.innerWidth, height: window.innerHeight };
  }

  /** Place the root once the cursor or the first pointer event says where. */
  function place(pointer: Point | null) {
    if (!pending || !tree) return;
    const result = resolvePlacement({
      cursor: pending.cursor,
      pointer,
      elapsedMs: performance.now() - pending.openedAt,
      viewport: viewport(),
    });
    if (!result) return;
    pending = null;
    clearTimeout(waitTimer);
    intent = openWheel(tree, result.point, viewport());
  }

  function reset() {
    intent = null;
    pending = null;
    clearTimeout(waitTimer);
    clearTimeout(hoverTimer);
  }

  function apply(effects: Effect[]) {
    for (const effect of effects) {
      switch (effect.type) {
        case "schedule":
          clearTimeout(hoverTimer);
          hoverTimer = setTimeout(() => {
            if (intent) apply(tick(intent, performance.now()));
          }, effect.delayMs);
          break;
        case "execute":
          reset();
          void execute(effect.id);
          break;
        case "close":
          reset();
          void hideWheel(true);
          break;
        case "openSettings":
          reset();
          void openSettings();
          break;
      }
    }
  }

  function point(event: MouseEvent): Point {
    return { x: event.clientX, y: event.clientY };
  }

  function onPointerMove(event: PointerEvent) {
    if (intent) apply(pointerMove(intent, point(event), performance.now()));
    else place(point(event));
  }

  function onClick(event: MouseEvent) {
    if (event.button !== 0) return;
    if (intent) apply(click(intent, point(event), performance.now()));
    else place(point(event));
  }

  function onWheel(event: WheelEvent) {
    if (!intent) return;
    // Lines and pages come from some mice; count them in pixels.
    const unit =
      event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16
      : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? window.innerHeight
      : 1;
    apply(scrollWheel(intent, event.deltaY * unit, point(event), performance.now()));
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!intent || !handlesKey(event.key)) return;
    event.preventDefault();
    apply(key(intent, event.key, performance.now()));
  }

  function opened(cursor: Point | null) {
    reset();
    pending = { cursor, openedAt: performance.now() };
    place(null);
    if (pending) waitTimer = setTimeout(() => place(null), POINTER_WAIT_MS);
  }

  /** Browser preview: replay `?at=…&moves=…&keys=…` (see preview.ts). */
  function replayPreview() {
    const script = readPreviewScript(window.location.search);
    if (script.background) document.body.style.background = script.background;
    opened(script.at);
    if (!intent) place(script.at ?? { x: window.innerWidth / 2, y: window.innerHeight / 2 });
    let now = performance.now();
    for (const move of script.moves) {
      if (!intent) return;
      pointerMove(intent, move, now);
      now += 1000;
      tick(intent, now);
    }
    for (const k of script.keys) {
      if (!intent) return;
      key(intent, k, now);
    }
  }

  onMount(() => {
    const stops: (() => void)[] = [];
    let disposed = false;
    const keep = (stop: () => void) => {
      if (disposed) stop();
      else stops.push(stop);
    };

    void getTree().then((root) => {
      if (disposed) return;
      setTree(root);
      if (!inTauri) {
        replayPreview();
        return;
      }
      void onWheelOpen((event) => opened(event.cursor)).then(keep);
      void onWheelClose(reset).then(keep);
      // Settings saved: the next open uses the new items.
      void onTreeChanged(setTree).then(keep);
    });

    return () => {
      disposed = true;
      stops.forEach((stop) => stop());
      reset();
    };
  });
</script>

<svelte:window
  onpointermove={onPointerMove}
  onpointerover={onPointerMove}
  onclick={onClick}
  oncontextmenu={(e) => e.preventDefault()}
  onwheel={onWheel}
  onkeydown={onKeyDown}
/>

<div class="overlay">
  {#if intent}
    {#each intent.levels as level, depth (level.key)}
      {@const aim = intent.aim}
      {@const armed = intent.armed}
      <Cylinder
        {level}
        {depth}
        aimedSlot={aim.depth === depth && aim.zone === "slot" ? aim.slot : null}
        hubAimed={aim.depth === depth && aim.zone === "hub" && intent.pointer !== null}
        openSlot={intent.levels[depth + 1]?.openedFrom ?? null}
        confirm={armed?.depth === depth ? (armed.byKey ? "key" : "click") : null}
      />
    {/each}
  {/if}
  <div class="announcer" aria-live="polite">{announcement}</div>
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: transparent;
    user-select: none;
    -webkit-user-select: none;
  }

  .overlay {
    position: fixed;
    inset: 0;
  }

  .announcer {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
