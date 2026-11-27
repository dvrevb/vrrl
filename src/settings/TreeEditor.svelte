<script lang="ts">
  // The item tree. Rows are numbered by chamber: the number is where the
  // item sits on the wheel, clockwise from the top, and the key that picks
  // it there. Items meant for other systems take no chamber here.
  //
  // Reorder by dragging a row (onto a group to put it inside), with
  // Alt+Up/Down, or with the buttons in the item's form.
  import { tick } from "svelte";
  import type { SvelteSet } from "svelte/reactivity";
  import type { GroupItem, Item, Os } from "../shared/types";
  import { showsOn } from "../shared/items";
  import { iconImageFor } from "../shared/appIcons.svelte";
  import { glyphFor, initialOf } from "../wheel/icons";
  import GlyphIcon from "./GlyphIcon.svelte";
  import { OS_NAMES, TYPE_NAMES } from "./labels";
  import { type AddableType, canMoveInto, isGroup } from "./tree";

  interface Props {
    root: GroupItem;
    os: Os;
    selectedId: string;
    expanded: SvelteSet<string>;
    /** Items with a problem to show. */
    flagged: Set<string>;
    /** The group dragged files would land in. */
    fileTarget: string | null;
    /** Where "Add item" puts new items, e.g. "Websites". */
    addTarget: string;
    onselect: (id: string) => void;
    onmove: (id: string, parentId: string, index: number) => void;
    onshift: (id: string, delta: -1 | 1) => void;
    onadd: (type: AddableType) => void;
  }

  let {
    root,
    os,
    selectedId,
    expanded,
    flagged,
    fileTarget,
    addTarget,
    onselect,
    onmove,
    onshift,
    onadd,
  }: Props = $props();

  const ADDABLE: AddableType[] = ["website", "app", "path", "script", "snippet", "password", "system", "group"];

  interface Row {
    item: Item;
    depth: number;
    parentId: string | null;
    index: number;
    /** The chamber number, or null for items not on this system. */
    number: number | null;
    /** Not on this system, by itself or through a group above it. */
    hidden: boolean;
    /** Not on this system by its own platforms. */
    ownHidden: boolean;
  }

  const rows = $derived.by((): Row[] => {
    const list: Row[] = [
      { item: root, depth: 0, parentId: null, index: 0, number: null, hidden: false, ownHidden: false },
    ];
    const visit = (group: GroupItem, depth: number, hiddenAbove: boolean) => {
      let number = 0;
      group.children.forEach((item, index) => {
        const ownHidden = !showsOn(item, os);
        const hidden = hiddenAbove || ownHidden;
        list.push({ item, depth, parentId: group.id, index, number: hidden ? null : ++number, hidden, ownHidden });
        if (isGroup(item) && expanded.has(item.id)) visit(item, depth + 1, hidden);
      });
    };
    visit(root, 1, false);
    return list;
  });

  const selectedIndex = $derived(rows.findIndex((r) => r.item.id === selectedId));

  let treeEl: HTMLDivElement | undefined = $state();

  function rowEl(id: string): HTMLElement | null {
    return treeEl?.querySelector<HTMLElement>(`[data-row="${CSS.escape(id)}"]`) ?? null;
  }

  // Keep the selected row in view, wherever the selection came from.
  $effect(() => {
    const id = selectedId;
    void tick().then(() => rowEl(id)?.scrollIntoView({ block: "nearest" }));
  });

  async function focusSelected() {
    await tick();
    rowEl(selectedId)?.focus();
  }

  function selectRow(index: number) {
    const row = rows[Math.max(0, Math.min(rows.length - 1, index))];
    if (!row) return;
    onselect(row.item.id);
    void focusSelected();
  }

  function toggle(id: string) {
    if (expanded.has(id)) expanded.delete(id);
    else expanded.add(id);
  }

  function onKeyDown(event: KeyboardEvent) {
    const row = rows[selectedIndex];
    if (!row) return;
    const { item } = row;
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      event.preventDefault();
      if (row.parentId) onshift(item.id, event.key === "ArrowUp" ? -1 : 1);
      void focusSelected();
      return;
    }
    switch (event.key) {
      case "ArrowDown":
        selectRow(selectedIndex + 1);
        break;
      case "ArrowUp":
        selectRow(selectedIndex - 1);
        break;
      case "Home":
        selectRow(0);
        break;
      case "End":
        selectRow(rows.length - 1);
        break;
      case "ArrowRight":
        if (isGroup(item) && row.parentId && !expanded.has(item.id)) expanded.add(item.id);
        else if (isGroup(item) && item.children.length) selectRow(selectedIndex + 1);
        break;
      case "ArrowLeft":
        if (isGroup(item) && row.parentId && expanded.has(item.id)) expanded.delete(item.id);
        else if (row.parentId) {
          onselect(row.parentId);
          void focusSelected();
        }
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  // Dragging rows.

  type Place = "before" | "after" | "inside";
  interface Drop {
    rowId: string;
    place: Place;
    parentId: string;
    index: number;
  }

  let press: { id: string; x: number; y: number } | null = null;
  let dragging = $state<string | null>(null);
  let drop = $state<Drop | null>(null);
  let dragged = false;

  function dropAt(x: number, y: number, id: string): Drop | null {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-row]");
    const row = el && rows.find((r) => r.item.id === el.dataset.row);
    if (!el || !row) return null;
    const { item } = row;
    const rect = el.getBoundingClientRect();
    const at = (y - rect.top) / rect.height;
    let target: Drop;
    if (!row.parentId) {
      target = { rowId: item.id, place: "inside", parentId: item.id, index: root.children.length };
    } else if (isGroup(item) && at > 0.25 && at < 0.75) {
      target = { rowId: item.id, place: "inside", parentId: item.id, index: item.children.length };
    } else if (isGroup(item) && at >= 0.75 && expanded.has(item.id) && item.children.length) {
      // Under an open group's row, its first child comes next.
      target = { rowId: item.id, place: "after", parentId: item.id, index: 0 };
    } else {
      const after = at >= 0.5;
      target = { rowId: item.id, place: after ? "after" : "before", parentId: row.parentId, index: row.index + (after ? 1 : 0) };
    }
    return canMoveInto(root, id, target.parentId) ? target : null;
  }

  function onPointerDown(event: PointerEvent) {
    dragged = false;
    if (event.button !== 0 || (event.target as Element).closest(".twisty")) return;
    const el = (event.target as Element).closest<HTMLElement>("[data-row]");
    const id = el?.dataset.row;
    if (!id || id === root.id) return;
    press = { id, x: event.clientX, y: event.clientY };
  }

  function onPointerMove(event: PointerEvent) {
    if (!press) return;
    if (!dragging) {
      if (Math.hypot(event.clientX - press.x, event.clientY - press.y) < 5) return;
      dragging = press.id;
      treeEl?.setPointerCapture(event.pointerId);
    }
    drop = dropAt(event.clientX, event.clientY, dragging);
    // Scroll when dragging near the top or bottom edge.
    if (treeEl) {
      const rect = treeEl.getBoundingClientRect();
      if (event.clientY < rect.top + 24) treeEl.scrollTop -= 8;
      else if (event.clientY > rect.bottom - 24) treeEl.scrollTop += 8;
    }
  }

  function endDrag(commit: boolean) {
    if (commit && dragging && drop) {
      expanded.add(drop.parentId);
      onmove(dragging, drop.parentId, drop.index);
      dragged = true;
    }
    press = null;
    dragging = null;
    drop = null;
  }

  function onRowClick(id: string) {
    if (dragged) {
      dragged = false;
      return;
    }
    onselect(id);
  }

  // The Add menu.

  let menuOpen = $state(false);
  let addButton: HTMLButtonElement | undefined = $state();
  let menuEl: HTMLDivElement | undefined = $state();

  async function openMenu() {
    menuOpen = true;
    await tick();
    menuEl?.querySelector<HTMLButtonElement>("button")?.focus();
  }

  function closeMenu(refocus: boolean) {
    menuOpen = false;
    if (refocus) addButton?.focus();
  }

  function onMenuKey(event: KeyboardEvent) {
    const buttons = [...(menuEl?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "Escape") closeMenu(true);
    else if (event.key === "ArrowDown") buttons[(at + 1) % buttons.length]?.focus();
    else if (event.key === "ArrowUp") buttons[(at - 1 + buttons.length) % buttons.length]?.focus();
    else return;
    event.preventDefault();
  }

  const typeGlyph = (type: AddableType) =>
    type === "group" ? null : glyphFor({ type, id: "", label: "" } as Item);
</script>

<svelte:window
  onpointerdown={(e) => {
    if (menuOpen && !menuEl?.contains(e.target as Node) && !addButton?.contains(e.target as Node)) closeMenu(false);
  }}
  onkeydown={(e) => {
    if (dragging && e.key === "Escape") endDrag(false);
  }}
/>

{#snippet cylinderMark()}
  <svg class="cylinder-mark" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
    <circle cx="12" cy="12" r="9" />
    {#each [0, 1, 2, 3, 4, 5] as k (k)}
      {@const a = -Math.PI / 2 + (k * Math.PI) / 3}
      <circle class="bore" cx={12 + Math.cos(a) * 5.4} cy={12 + Math.sin(a) * 5.4} r="1.6" />
    {/each}
  </svg>
{/snippet}

<div class="tree-pane">
  <div
    class="tree"
    role="tree"
    aria-label="Wheel items"
    tabindex="-1"
    bind:this={treeEl}
    onkeydown={onKeyDown}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={() => endDrag(true)}
    onpointercancel={() => endDrag(false)}
  >
    {#each rows as row (row.item.id)}
      {@const item = row.item}
      {@const group = isGroup(item)}
      {@const isRoot = row.parentId === null}
      {@const open = isRoot || expanded.has(item.id)}
      {@const name = isRoot ? "Wheel" : item.label.trim()}
      {@const target = drop?.rowId === item.id ? drop.place : null}
      <!-- svelte-ignore a11y_click_events_have_key_events (the tree handles keys for every row: roving focus) -->
      <div
        class="row"
        class:root={isRoot}
        class:selected={item.id === selectedId}
        class:hidden={row.hidden}
        class:dragging={dragging === item.id}
        class:drop-before={target === "before"}
        class:drop-after={target === "after"}
        class:drop-inside={target === "inside"}
        class:file-target={fileTarget === item.id}
        style:--depth={row.depth}
        role="treeitem"
        aria-level={row.depth + 1}
        aria-selected={item.id === selectedId}
        aria-expanded={group && !isRoot ? open : undefined}
        tabindex={item.id === selectedId ? 0 : -1}
        data-row={item.id}
        data-drop-group={group ? item.id : row.parentId}
        onclick={() => onRowClick(item.id)}
      >
        <span class="twisty">
          {#if group && !isRoot}
            <button
              type="button"
              tabindex="-1"
              aria-hidden="true"
              class:open
              onclick={(e) => {
                e.stopPropagation();
                toggle(item.id);
              }}
            >
              <svg viewBox="0 0 12 12" width="12" height="12"><path d="M4 2.5 7.5 6 4 9.5" /></svg>
            </button>
          {/if}
        </span>
        <span class="number" aria-hidden="true">{row.number ?? ""}</span>
        {#if isRoot}
          {@render cylinderMark()}
        {:else}
          <GlyphIcon
            glyph={glyphFor(item)}
            image={iconImageFor(item)}
            initial={initialOf(name || TYPE_NAMES[item.type])}
          />
        {/if}
        <span class="label" class:unnamed={!name}>{name || `New ${TYPE_NAMES[item.type].toLowerCase()}`}</span>
        {#if row.ownHidden}<span class="tag">Not on {OS_NAMES[os]}</span>{/if}
        {#if flagged.has(item.id)}<span class="flag" title="Needs a fix before saving"></span>{/if}
        {#if row.number !== null}<span class="visually-hidden">, chamber {row.number}</span>{/if}
      </div>
    {/each}
  </div>

  <div class="tree-footer">
    {#if menuOpen}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the menu's buttons) -->
      <div class="add-menu" role="group" aria-label="Add to {addTarget}" bind:this={menuEl} onkeydown={onMenuKey} tabindex="-1">
        <p class="menu-title">Add to {addTarget}</p>
        {#each ADDABLE as type (type)}
          <button
            type="button"
            class="menu-item"
            onclick={() => {
              closeMenu(false);
              onadd(type);
            }}
          >
            {#if type === "group"}
              {@render cylinderMark()}
            {:else}
              <GlyphIcon glyph={typeGlyph(type)} />
            {/if}
            {TYPE_NAMES[type]}
          </button>
        {/each}
      </div>
    {/if}
    <button
      type="button"
      class="button add"
      aria-expanded={menuOpen}
      bind:this={addButton}
      onclick={() => (menuOpen ? closeMenu(true) : openMenu())}
    >
      <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg>
      Add item
    </button>
  </div>
</div>

<style>
  .tree-pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--sidebar);
    border-right: 1px solid var(--rule);
  }

  .tree {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 8px 0;
    outline: none;
  }

  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 12px 0 calc(6px + (var(--depth) - 1) * 18px);
    font-stretch: 94%;
    cursor: default;
    user-select: none;
    -webkit-user-select: none;
  }

  .row.root {
    padding-left: 12px;
    font-weight: 600;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.selected {
    background: var(--selected);
    box-shadow: inset 3px 0 0 var(--brass);
  }

  .row:focus-visible {
    outline-offset: -2px;
  }

  .row.hidden .label,
  .row.hidden :global(.glyph-icon) {
    color: var(--ink-muted);
  }

  .row.dragging {
    opacity: 0.45;
  }

  .row.drop-before::before,
  .row.drop-after::after {
    content: "";
    position: absolute;
    left: calc(30px + (var(--depth) - 1) * 18px);
    right: 8px;
    height: 2px;
    background: var(--focus);
  }

  .row.drop-before::before {
    top: -1px;
  }

  .row.drop-after::after {
    bottom: -1px;
  }

  .row.drop-inside,
  .row.file-target {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .twisty {
    display: inline-flex;
    width: 18px;
    justify-content: center;
    flex: none;
  }

  .row.root .twisty {
    display: none;
  }

  .twisty button {
    display: inline-flex;
    padding: 2px;
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--ink-muted);
    cursor: pointer;
  }

  .twisty svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 120ms ease-out;
  }

  .twisty button.open svg {
    transform: rotate(90deg);
  }

  @media (prefers-reduced-motion: reduce) {
    .twisty svg {
      transition: none;
    }
  }

  .number {
    flex: none;
    width: 14px;
    text-align: right;
    font-size: 12px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }

  .row.root .number {
    display: none;
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label.unnamed {
    font-style: italic;
    color: var(--ink-muted);
  }

  .tag {
    flex: none;
    font-size: 12px;
    color: var(--ink-muted);
  }

  .flag {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--oxide);
  }

  .cylinder-mark {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }

  .cylinder-mark .bore {
    fill: currentColor;
    stroke: none;
  }

  .tree-footer {
    position: relative;
    padding: 10px 12px;
    border-top: 1px solid var(--rule);
  }

  .add svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }

  .add-menu {
    position: absolute;
    left: 12px;
    bottom: calc(100% - 4px);
    z-index: 2;
    min-width: 200px;
    padding: 6px;
    border: 1px solid var(--rule);
    border-radius: 6px;
    background: var(--pane);
    box-shadow: 0 8px 24px rgba(8, 12, 18, 0.22);
  }

  .menu-title {
    padding: 4px 8px 6px;
    font-size: 12px;
    line-height: 16px;
    color: var(--ink-muted);
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: 4px;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .menu-item:hover,
  .menu-item:focus-visible {
    background: var(--hover);
  }
</style>
