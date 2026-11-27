<script lang="ts">
  // The group being edited, drawn by the wheel's own Cylinder at the size
  // the wheel shows it, with only this system's items. The chamber of the
  // selected item is lit; pointing at a chamber names its item in the hub,
  // and clicking selects it.
  import type { GroupItem, Os } from "../shared/types";
  import { forOs } from "../shared/items";
  import Cylinder from "../wheel/Cylinder.svelte";
  import {
    HUB_RATIO,
    ROOT_RADIUS,
    SUB_SCALE,
    chamberCount,
    isPaged,
    normalizedDistance,
    zoneAt,
  } from "../wheel/geometry";
  import { type Level, itemInSlot } from "../wheel/intent";
  import { OS_NAMES } from "./labels";

  interface Props {
    group: GroupItem;
    /** 0 for the root wheel; sub-wheels are drawn smaller. */
    depth: number;
    /** Whether this system's wheel has the group at all. */
    shown: boolean;
    os: Os;
    selectedId: string;
    onselect: (id: string) => void;
  }

  let { group, depth, shown: groupShown, os, selectedId, onselect }: Props = $props();

  /**
   * The box fits the root wheel's body, so switching groups doesn't move the
   * form. The shadow around the rim may spill over it.
   */
  const BOX = ROOT_RADIUS * 2 + 48;

  const shown = $derived(forOs(group, os));
  const count = $derived(shown.children.length);
  const hiddenCount = $derived(group.children.length - count);
  const radius = $derived(depth === 0 ? ROOT_RADIUS : ROOT_RADIUS * SUB_SCALE);
  const chambers = $derived(chamberCount(count));
  const paged = $derived(isPaged(count, chambers));
  const selectedIndex = $derived(shown.children.findIndex((c) => c.id === selectedId));
  /** A turning cylinder turns far enough to show the selected item. */
  const offset = $derived(paged && selectedIndex >= chambers ? selectedIndex - chambers + 1 : 0);
  const selectedSlot = $derived(selectedIndex < 0 ? null : (selectedIndex - offset + count) % count);

  const center = { x: BOX / 2, y: BOX / 2 };
  const level = $derived<Level>({
    key: 0,
    group: shown,
    center,
    radius,
    hubRadius: radius * HUB_RATIO,
    chambers,
    offset,
    openedFrom: null,
    spinSeq: 0,
    spinDir: 1,
  });

  let hovered = $state<number | null>(null);
  let box: HTMLDivElement | undefined = $state();

  function slotAt(event: MouseEvent): number | null {
    if (!box) return null;
    const rect = box.getBoundingClientRect();
    const p = { x: event.clientX - rect.left, y: event.clientY - rect.top };
    if (normalizedDistance({ center, radius }, p) > 1) return null;
    const zone = zoneAt({ center, radius }, level.hubRadius, chambers, p);
    return zone.kind === "slot" && itemInSlot(level, zone.slot) ? zone.slot : null;
  }

  const caption = $derived.by(() => {
    if (!groupShown) return `This group doesn't show on ${OS_NAMES[os]}, so neither does anything in it.`;
    const notes: string[] = [];
    if (count === 0) notes.push("This group is empty. Add an item or drop an app here.");
    else if (paged) notes.push(`${count} items. The wheel turns to show ${chambers} at a time.`);
    if (hiddenCount > 0) {
      notes.push(
        `${hiddenCount === 1 ? "1 more item doesn't" : `${hiddenCount} more items don't`} show on ${OS_NAMES[os]}.`,
      );
    }
    return notes.join(" ");
  });
</script>

<figure class="preview">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (a pointer shortcut; the tree is the keyboard way to select) -->
  <div
    class="stage"
    class:pointing={hovered !== null}
    style:width="{BOX}px"
    style:height="{BOX}px"
    bind:this={box}
    onpointermove={(e) => (hovered = slotAt(e))}
    onpointerleave={() => (hovered = null)}
    onclick={(e) => {
      const slot = slotAt(e);
      const item = slot === null ? null : itemInSlot(level, slot);
      if (item) onselect(item.id);
    }}
  >
    {#key group.id}
      <Cylinder {level} {depth} aimedSlot={hovered ?? selectedSlot} hubAimed={false} openSlot={null} />
    {/key}
  </div>
  {#if caption}<figcaption>{caption}</figcaption>{/if}
</figure>

<style>
  .preview {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }

  .stage {
    position: relative;
    flex: none;
  }

  .stage.pointing {
    cursor: pointer;
  }

  figcaption {
    max-width: 320px;
    text-align: center;
    color: var(--ink-muted);
  }
</style>
