<script lang="ts">
  // The wheel overlay: a chain of cylinders opened from the root at the
  // cursor. The decisions live in intent.ts; this component feeds it input
  // and carries out its effects.
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import {
    copySecret,
    copyUsername,
    execute,
    getTree,
    hideWheel,
    inTauri,
    onTreeChanged,
    onVaultStatus,
    onWheelClose,
    onWheelOpen,
    onWheelRelease,
    openSettings,
    setPreviewVault,
    vaultStatus,
    vaultUnlock,
  } from "../shared/api";
  import type { GroupItem, Point, VaultError, VaultState } from "../shared/types";
  import { preloadIcons, refreshSiteIcons } from "../shared/appIcons.svelte";
  import { FADE_MS, LOCK_MS, SUB_LOCK_MS, type Sound, play, playAll } from "../shared/sound";
  import Cylinder from "./Cylinder.svelte";
  import UnlockPlate from "./UnlockPlate.svelte";
  import {
    type Effect,
    type Intent,
    aimedItem,
    click,
    handlesKey,
    hubAt,
    key,
    openWheel,
    pointerMove,
    release,
    scrollWheel,
    secondary,
    tick,
  } from "./intent";
  import { POINTER_WAIT_MS, resolvePlacement } from "./placement";
  import { readPreviewScript } from "./preview";
  import { REEL_HOLD_MS, REEL_MS, REEL_TOTAL_MS, reelTicks } from "./reel";
  import { type Heard, listen } from "./sounds";
  import { placePlate } from "./unlock";

  let tree: GroupItem | null = null;
  let intent = $state<Intent | null>(null);
  let pending: { cursor: Point | null; openedAt: number } | null = null;
  /** Settings' Sound is on (`wheel://open` says so each time). */
  let soundOn = false;
  let heard: Heard = new Map();

  // The easter egg (reel.ts): hold a cylinder's hub and it's flicked round.
  // A cylinder spins when its count here, by level key, is bumped.
  let reels = $state<Record<number, number>>({});
  let holdTimer: ReturnType<typeof setTimeout> | undefined;
  /** The depth of the hub being held, while its flick waits. */
  let holding: number | null = null;
  /** The press being held ended in a flick: its click isn't a click on Settings. */
  let flicked = false;
  /** Until when (`performance.now()`) the cylinder spins and the wheel ignores input. */
  let reelingUntil = 0;
  const reeling = () => performance.now() < reelingUntil;
  let waitTimer: ReturnType<typeof setTimeout> | undefined;
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;

  let vault = $state<VaultState>("locked");
  /**
   * A password chosen while the vault was locked (or missing): the wheel
   * holds still and asks for the master password under its cylinder.
   */
  let unlock = $state<{
    id: string;
    label: string;
    depth: number;
    missing: boolean;
    busy: boolean;
    error: string | null;
  } | null>(null);

  const unlockLevel = $derived(unlock && intent ? intent.levels[unlock.depth] : undefined);

  /** What the hub says under a password while it can't be copied. */
  const VAULT_NOTES: Record<VaultState, string | null> = {
    unlocked: null,
    locked: "Locked",
    missing: "No vault",
    unreadable: "Unreadable",
  };
  const vaultNote = $derived(VAULT_NOTES[vault]);

  const announcement = $derived.by(() => {
    const item = intent ? aimedItem(intent) : null;
    const label = item?.label ?? "";
    if (label && intent?.armed) return `${label}. Choose it again to confirm.`;
    if (item?.type === "password" && vaultNote) return `${label}. ${vaultNote}.`;
    return label;
  });

  /** Use `root` from now on, and fetch its app and site icons before the wheel opens. */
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

  /** Play `kind` if Sound is on: a lock as its cylinder locks into place (or its fade ends), the rest at once. */
  function hear(kind: Sound) {
    if (!soundOn) return;
    const reduced = prefersReducedMotion.current;
    const delay =
      kind === "lock" ? (reduced ? FADE_MS : LOCK_MS)
      : kind === "subLock" ? (reduced ? FADE_MS : SUB_LOCK_MS)
      : 0;
    void play(kind, delay);
  }

  // Cylinders lock in as they open and tick as they turn.
  $effect(() => {
    const result = listen(heard, intent?.levels ?? []);
    heard = result.heard;
    for (const kind of result.sounds) hear(kind);
  });

  function reset() {
    intent = null;
    pending = null;
    unlock = null;
    clearTimeout(waitTimer);
    clearTimeout(hoverTimer);
    letGo();
    flicked = false;
    reelingUntil = 0;
    reels = {};
  }

  /**
   * Flick the cylinder at `depth` round: it spins (unless motion is
   * reduced), ticking as each chamber passes the bolt, and is swung shut as
   * the bolt catches it. The sound plays whatever the Sound setting: the
   * user asked for it.
   */
  function flick(depth: number) {
    holding = null;
    const level = intent?.levels[depth];
    if (!level) return;
    flicked = true;
    if (prefersReducedMotion.current) {
      void play("reload");
      return;
    }
    reelingUntil = performance.now() + REEL_TOTAL_MS;
    reels[level.key] = (reels[level.key] ?? 0) + 1;
    const ticks = reelTicks(level.chambers).slice(0, -1);
    void playAll([
      ...ticks.map((delayMs) => ({ sound: "tick" as const, delayMs })),
      { sound: "reload", delayMs: REEL_MS },
    ]);
  }

  /** The held hub was let go, or left, before its flick. */
  function letGo() {
    clearTimeout(holdTimer);
    holding = null;
  }

  function onPointerDown(event: PointerEvent) {
    letGo();
    flicked = false;
    if (event.button !== 0 || !intent || unlock || reeling()) return;
    const depth = hubAt(intent, point(event));
    if (depth === null) return;
    holding = depth;
    holdTimer = setTimeout(() => flick(depth), REEL_HOLD_MS);
  }

  /** Copy a password; if the vault is locked or missing, ask about it instead. */
  async function copyPassword(id: string) {
    const item = intent ? aimedItem(intent) : null;
    const depth = intent?.aim.depth ?? 0;
    try {
      await copySecret(id);
      hear("hammer");
      reset();
    } catch (e) {
      const error = e as VaultError;
      if (!intent || (error.kind !== "locked" && error.kind !== "missing")) return;
      clearTimeout(hoverTimer);
      unlock = {
        id,
        label: item?.id === id ? item.label : "",
        depth,
        missing: error.kind === "missing",
        busy: false,
        error: null,
      };
    }
  }

  async function submitUnlock(password: string) {
    if (!unlock) return;
    unlock.busy = true;
    unlock.error = null;
    try {
      await vaultUnlock(password);
    } catch (e) {
      if (unlock) {
        unlock.busy = false;
        unlock.error = (e as VaultError).message ?? String(e);
      }
      return;
    }
    if (unlock) await copyPassword(unlock.id);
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
          hear("hammer");
          reset();
          void execute(effect.id);
          break;
        case "copySecret":
          // The hammer falls once it's copied: a locked vault asks first.
          void copyPassword(effect.id);
          break;
        case "copyUsername":
          hear("hammer");
          reset();
          void copyUsername(effect.id);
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
    // While the master password is asked for, or the cylinder spins, the wheel holds still.
    if (unlock || reeling()) return;
    // Leaving the held hub lets go of the flick.
    if (intent && holding !== null && hubAt(intent, point(event)) !== holding) letGo();
    if (intent) apply(pointerMove(intent, point(event), performance.now()));
    else place(point(event));
  }

  function onClick(event: MouseEvent) {
    if (event.button !== 0) return;
    if (flicked || reeling()) {
      flicked = false;
      return;
    }
    if (unlock) {
      // A click away from the plate puts the question away.
      if (!(event.target as Element).closest(".plate")) unlock = null;
      return;
    }
    if (intent) apply(click(intent, point(event), performance.now()));
    else place(point(event));
  }

  /** The mouse button held to open the wheel was let go (Rust saw it, not the page). */
  function onRelease() {
    if (intent && !unlock && !reeling()) apply(release(intent, performance.now()));
  }

  function onContextMenu(event: MouseEvent) {
    event.preventDefault();
    if (intent && !unlock && !reeling()) apply(secondary(intent, point(event), performance.now()));
  }

  function onWheel(event: WheelEvent) {
    if (!intent || unlock || reeling()) return;
    // Lines and pages come from some mice; count them in pixels.
    const unit =
      event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16
      : event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? window.innerHeight
      : 1;
    apply(scrollWheel(intent, event.deltaY * unit, point(event), performance.now()));
  }

  function onKeyDown(event: KeyboardEvent) {
    if (unlock) {
      // Typing goes to the field; Esc puts the question away.
      if (event.key === "Escape") {
        event.preventDefault();
        unlock = null;
      }
      return;
    }
    if (!intent) return;
    if (reeling() && event.key !== "Escape") {
      event.preventDefault();
      return;
    }
    if (event.key === "Enter" && event.shiftKey) {
      event.preventDefault();
      apply(secondary(intent, null, performance.now()));
      return;
    }
    if (!handlesKey(event.key)) return;
    event.preventDefault();
    apply(key(intent, event.key, performance.now()));
  }

  function opened(cursor: Point | null, click = false) {
    reset();
    soundOn = click;
    pending = { cursor, openedAt: performance.now() };
    place(null);
    if (pending) waitTimer = setTimeout(() => place(null), POINTER_WAIT_MS);
  }

  /** Browser preview: replay `?at=…&moves=…&keys=…&vault=…` (see preview.ts). */
  function replayPreview() {
    const script = readPreviewScript(window.location.search);
    if (script.background) document.body.style.background = script.background;
    if (script.vault) setPreviewVault(script.vault);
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
      // Effects that reach Rust (running, copying) play out; the rest
      // already happened to the intent.
      const effects = key(intent, k, now).filter((e) => e.type === "copySecret");
      apply(effects);
    }
  }

  onMount(() => {
    const stops: (() => void)[] = [];
    let disposed = false;
    const keep = (stop: () => void) => {
      if (disposed) stop();
      else stops.push(stop);
    };

    void onVaultStatus((status) => (vault = status.state)).then(keep);

    void Promise.all([getTree(), vaultStatus()]).then(([root, status]) => {
      if (disposed) return;
      setTree(root);
      vault = status.state;
      if (!inTauri) {
        replayPreview();
        return;
      }
      void onWheelOpen((event) => opened(event.cursor, event.click)).then(keep);
      void onWheelClose(reset).then(keep);
      void onWheelRelease(onRelease).then(keep);
      // Settings saved: the next open uses the new items, and site icons
      // may have been turned on or off.
      void onTreeChanged((root) => {
        refreshSiteIcons();
        setTree(root);
      }).then(keep);
    });

    return () => {
      disposed = true;
      stops.forEach((stop) => stop());
      reset();
    };
  });
</script>

<svelte:window
  onpointerdown={onPointerDown}
  onpointerup={letGo}
  onpointercancel={letGo}
  onpointermove={onPointerMove}
  onpointerover={onPointerMove}
  onclick={onClick}
  oncontextmenu={onContextMenu}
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
        reel={reels[level.key] ?? 0}
        aimedSlot={aim.depth === depth && aim.zone === "slot" ? aim.slot : null}
        hubAimed={aim.depth === depth && aim.zone === "hub" && intent.pointer !== null}
        openSlot={intent.levels[depth + 1]?.openedFrom ?? null}
        confirm={armed?.depth === depth ? (armed.byKey ? "key" : "click") : null}
        {vaultNote}
      />
    {/each}
    {#if unlock && unlockLevel}
      {@const others = intent.levels.filter((level) => level !== unlockLevel)}
      <UnlockPlate
        placement={placePlate(unlockLevel.center, unlockLevel.radius, intent.viewport, others)}
        label={unlock.label}
        missing={unlock.missing}
        busy={unlock.busy}
        error={unlock.error}
        onsubmit={(password) => void submitUnlock(password)}
        onsetup={() => {
          reset();
          void openSettings(true);
        }}
      />
    {/if}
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
