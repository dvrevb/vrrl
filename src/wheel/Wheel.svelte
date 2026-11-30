<script lang="ts">
  // The wheel overlay: a chain of cylinders opened from the root at the
  // cursor. The decisions live in intent.ts; this component feeds it input
  // and carries out its effects.
  import { onMount } from "svelte";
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
  import { preloadIcons } from "../shared/appIcons.svelte";
  import Cylinder from "./Cylinder.svelte";
  import UnlockPlate from "./UnlockPlate.svelte";
  import {
    type Effect,
    type Intent,
    aimedItem,
    click,
    handlesKey,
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
  import { placePlate } from "./unlock";

  let tree: GroupItem | null = null;
  let intent = $state<Intent | null>(null);
  let pending: { cursor: Point | null; openedAt: number } | null = null;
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
    unlock = null;
    clearTimeout(waitTimer);
    clearTimeout(hoverTimer);
  }

  /** Copy a password; if the vault is locked or missing, ask about it instead. */
  async function copyPassword(id: string) {
    const item = intent ? aimedItem(intent) : null;
    const depth = intent?.aim.depth ?? 0;
    try {
      await copySecret(id);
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
          reset();
          void execute(effect.id);
          break;
        case "copySecret":
          void copyPassword(effect.id);
          break;
        case "copyUsername":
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
    // While the master password is asked for, the wheel holds still.
    if (unlock) return;
    if (intent) apply(pointerMove(intent, point(event), performance.now()));
    else place(point(event));
  }

  function onClick(event: MouseEvent) {
    if (event.button !== 0) return;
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
    if (intent && !unlock) apply(release(intent, performance.now()));
  }

  function onContextMenu(event: MouseEvent) {
    event.preventDefault();
    if (intent && !unlock) apply(secondary(intent, point(event), performance.now()));
  }

  function onWheel(event: WheelEvent) {
    if (!intent || unlock) return;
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
    if (event.key === "Enter" && event.shiftKey) {
      event.preventDefault();
      apply(secondary(intent, null, performance.now()));
      return;
    }
    if (!handlesKey(event.key)) return;
    event.preventDefault();
    apply(key(intent, event.key, performance.now()));
  }

  function opened(cursor: Point | null) {
    reset();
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
      void onWheelOpen((event) => opened(event.cursor)).then(keep);
      void onWheelClose(reset).then(keep);
      void onWheelRelease(onRelease).then(keep);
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
