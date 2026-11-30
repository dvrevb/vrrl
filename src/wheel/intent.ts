// What the user is aiming at, and what to do about it.
//
// The wheel is a chain of open cylinders: the root, then each sub-wheel
// opened from a group chamber of the one before. These functions mutate an
// `Intent` and return effects for the component to carry out, so they can be
// tested without a DOM or real timers: time comes in as `now` (ms).

import type { GroupItem, Item, Point } from "../shared/types";
import {
  HUB_RATIO,
  ROOT_RADIUS,
  SUB_SCALE,
  type Disc,
  type Size,
  type Zone,
  chamberCount,
  clampDisc,
  inCone,
  isPaged,
  itemIndexAt,
  normalizedDistance,
  placeChild,
  slotAngle,
  zoneAt,
} from "./geometry";

/** How long the pointer rests on a group chamber before its sub-wheel opens. */
export const HOVER_DELAY_MS = 120;
/**
 * How long the pointer may stop while crossing other chambers on its way to
 * a sub-wheel before the chamber under it takes the aim.
 */
export const HEADING_GRACE_MS = 250;
/** Scroll distance (px) that turns a cylinder by one chamber. */
export const SCROLL_STEP = 50;
/** Pointer moves shorter than this don't take over from the keyboard. */
const POINTER_SLOP = 2;

/**
 * System actions that end your session or can't be undone, or that a
 * stray click shouldn't set off (sleep): the wheel asks for a second click.
 */
const CONFIRMED_ACTIONS = new Set(["sleep", "restart", "shutdown", "emptyTrash"]);

/** Whether running `item` takes a second click (or key press) to confirm. */
export function needsConfirmation(item: Item): boolean {
  return item.type === "system" && CONFIRMED_ACTIONS.has(item.action);
}

export interface Level {
  /** Unique per opened cylinder, so a reopened group animates in again. */
  key: number;
  group: GroupItem;
  center: Point;
  radius: number;
  hubRadius: number;
  chambers: number;
  /** How far a paged cylinder has turned, in chambers. */
  offset: number;
  /** The parent chamber that opened this cylinder (null for the root). */
  openedFrom: number | null;
  /** Bumped on every turn, with the turn's direction, to drive the animation. */
  spinSeq: number;
  spinDir: 1 | -1;
}

export type Aim =
  | { depth: number; zone: "hub" }
  | { depth: number; zone: "slot"; slot: number }
  | { depth: number; zone: "out" };

export interface Intent {
  levels: Level[];
  aim: Aim;
  /** A group chamber waiting out the hover delay before its sub-wheel opens. */
  pending: { depth: number; slot: number; due: number } | null;
  viewport: Size;
  /** Last pointer position, or null until the pointer moves. */
  pointer: Point | null;
  /**
   * Where the pointer last was on the chamber that opened the deepest
   * sub-wheel. Heading from there toward that sub-wheel, the pointer may
   * cross other chambers without closing it.
   */
  headingFrom: Point | null;
  /** While the pointer crosses other chambers toward the deepest sub-wheel: when it counts as stopped. */
  graceUntil: number | null;
  /** Scroll distance accumulated toward the next turn. */
  scroll: number;
  /**
   * A chamber whose item asked to be confirmed: choosing it again runs it,
   * aiming anywhere else forgets it. `byKey` says how it was chosen.
   */
  armed: { depth: number; slot: number; byKey: boolean } | null;
  nextKey: number;
}

export type Effect =
  | { type: "execute"; id: string }
  /** A password item: Rust copies its password, or says the vault is locked. */
  | { type: "copySecret"; id: string }
  | { type: "copyUsername"; id: string }
  | { type: "close" }
  | { type: "openSettings" }
  /** Call `tick` again after this delay. */
  | { type: "schedule"; delayMs: number };

const NONE: Effect[] = [];

export function openWheel(root: GroupItem, at: Point, viewport: Size): Intent {
  const s: Intent = {
    levels: [],
    aim: { depth: 0, zone: "hub" },
    pending: null,
    viewport,
    pointer: null,
    headingFrom: null,
    graceUntil: null,
    scroll: 0,
    armed: null,
    nextKey: 0,
  };
  s.levels.push(makeLevel(s, root, clampDisc(at, ROOT_RADIUS, viewport), ROOT_RADIUS, null));
  return s;
}

/** The item in chamber `slot`, or null for an empty chamber. */
export function itemInSlot(level: Level, slot: number): Item | null {
  const items = level.group.children;
  const index = itemIndexAt(slot, level.offset, items.length, level.chambers);
  return index === null ? null : (items[index] ?? null);
}

/** The depth of the cylinder whose hub `p` is on (0 is the root's, where Settings is), or null. */
export function hubAt(s: Intent, p: Point): number | null {
  const depth = targetDepth(s, p);
  return zoneOf(s.levels[depth]!, p).kind === "hub" ? depth : null;
}

/** The item being aimed at, if any. */
export function aimedItem(s: Intent): Item | null {
  if (s.aim.zone !== "slot") return null;
  const level = s.levels[s.aim.depth];
  return level ? itemInSlot(level, s.aim.slot) : null;
}

export function pointerMove(s: Intent, p: Point, now: number): Effect[] {
  if (s.pointer && Math.hypot(p.x - s.pointer.x, p.y - s.pointer.y) < POINTER_SLOP) {
    return NONE;
  }
  return aimAt(s, p, now, true);
}

export function click(s: Intent, p: Point, now: number): Effect[] {
  // A click is deliberate: it acts on what's under it, even mid-way to a sub-wheel.
  aimAt(s, p, now, false);
  const aim = s.aim;
  switch (aim.zone) {
    case "out":
      return [{ type: "close" }];
    case "hub":
      return aim.depth === 0 ? [{ type: "openSettings" }] : NONE;
    case "slot":
      return activate(s, aim.depth, aim.slot, false);
  }
}

/**
 * The mouse button held to open the wheel was let go, where the pointer
 * last was. Over a chamber, that chooses it, as a click does; outside the
 * wheel, it closes. Over a hub, or before the pointer moved at all, the
 * wheel stays open for clicking.
 */
export function release(s: Intent, now: number): Effect[] {
  if (!s.pointer) return NONE;
  aimAt(s, s.pointer, now, false);
  const aim = s.aim;
  switch (aim.zone) {
    case "out":
      return [{ type: "close" }];
    case "hub":
      return NONE;
    case "slot":
      return activate(s, aim.depth, aim.slot, false);
  }
}

/**
 * A right-click (`p`), or Shift+Enter on the aimed chamber (no `p`): copy a
 * password item's user name. Anything else is only aimed at.
 */
export function secondary(s: Intent, p: Point | null, now: number): Effect[] {
  const effects = p ? aimAt(s, p, now, false) : [];
  const item = aimedItem(s);
  if (item?.type !== "password" || !item.username?.trim()) return effects;
  s.armed = null;
  return [...effects, { type: "copyUsername", id: item.id }];
}

/** Advance the hover delay, or the grace for a pointer heading to a sub-wheel. */
export function tick(s: Intent, now: number): Effect[] {
  if (s.graceUntil !== null) {
    if (now < s.graceUntil) return [{ type: "schedule", delayMs: s.graceUntil - now }];
    // The pointer stopped short of the sub-wheel: aim at what it rests on.
    s.graceUntil = null;
    return s.pointer ? aimAt(s, s.pointer, now, false) : NONE;
  }
  const pending = s.pending;
  if (!pending) return NONE;
  if (now < pending.due) return [{ type: "schedule", delayMs: pending.due - now }];
  s.pending = null;
  const aim = s.aim;
  const stillAimed =
    aim.zone === "slot" && aim.depth === pending.depth && aim.slot === pending.slot;
  if (stillAimed && s.levels.length === pending.depth + 1) {
    openChild(s, pending.depth, pending.slot);
    s.headingFrom = s.pointer;
  }
  return NONE;
}

/**
 * A wheel/trackpad scroll over a cylinder that holds more items than
 * chambers. Small deltas add up, so trackpad inertia and high-resolution
 * wheels turn it one chamber at a time.
 */
export function scrollWheel(s: Intent, deltaY: number, p: Point | null, now: number): Effect[] {
  const depth = p ? targetDepth(s, p) : s.aim.depth;
  const level = s.levels[depth]!;
  if (!isPaged(level.group.children.length, level.chambers)) {
    s.scroll = 0;
    return NONE;
  }
  if (Math.sign(deltaY) !== Math.sign(s.scroll)) s.scroll = 0;
  s.scroll += deltaY;
  if (Math.abs(s.scroll) < SCROLL_STEP) return NONE;
  const dir = s.scroll > 0 ? 1 : -1;
  s.scroll = 0;
  return turn(s, depth, dir, now, true);
}

export function key(s: Intent, k: string, now: number): Effect[] {
  // The keyboard moves the aim directly; no pointer is on its way anywhere.
  s.headingFrom = null;
  s.graceUntil = null;
  const depth = s.aim.depth;
  const level = s.levels[depth]!;
  switch (k) {
    case "Escape":
      return [{ type: "close" }];
    case "Enter":
    case " ":
      return s.aim.zone === "slot" ? activate(s, depth, s.aim.slot, true) : NONE;
    case "Backspace":
      return back(s);
    case "ArrowRight":
    case "ArrowDown":
      return step(s, 1, now);
    case "ArrowLeft":
    case "ArrowUp":
      return step(s, -1, now);
  }
  if (/^[1-9]$/.test(k)) {
    const slot = Number(k) - 1;
    if (slot >= level.chambers) return NONE;
    setAim(s, { depth, zone: "slot", slot }, now, false);
    return activate(s, depth, slot, true);
  }
  return NONE;
}

/** Whether `key` handles this key, so the component can prevent its default. */
export function handlesKey(k: string): boolean {
  return /^(Escape|Enter| |Backspace|Arrow(Right|Left|Up|Down)|[1-9])$/.test(k);
}

function makeLevel(
  s: Intent,
  group: GroupItem,
  center: Point,
  radius: number,
  openedFrom: number | null,
): Level {
  return {
    key: s.nextKey++,
    group,
    center,
    radius,
    hubRadius: radius * HUB_RATIO,
    chambers: chamberCount(group.children.length),
    offset: 0,
    openedFrom,
    spinSeq: 0,
    spinDir: 1,
  };
}

/**
 * Aim at what's under `p`. With `guarded`, a pointer heading for the
 * deepest sub-wheel keeps it open while it crosses other chambers, as long
 * as it keeps closing in.
 */
function aimAt(s: Intent, p: Point, now: number, guarded: boolean): Effect[] {
  const from = s.pointer;
  s.pointer = p;
  const depth = targetDepth(s, p);
  const aim = toAim(depth, zoneOf(s.levels[depth]!, p));

  if (guarded && from && headingForDeepest(s, aim, p)) {
    const target = s.levels[s.levels.length - 1]!.center;
    if (s.graceUntil === null || closer(p, from, target)) {
      s.graceUntil = now + HEADING_GRACE_MS;
    }
    return [{ type: "schedule", delayMs: s.graceUntil - now }];
  }

  s.graceUntil = null;
  const effects = setAim(s, aim, now, true);
  s.headingFrom = onDeepestOpener(s) ? p : null;
  return effects;
}

/** Whether `aim` would close the deepest sub-wheel although `p` is on its way there. */
function headingForDeepest(s: Intent, aim: Aim, p: Point): boolean {
  const deepest = s.levels.length - 1;
  if (!s.headingFrom || aim.zone === "out" || aim.depth >= deepest) return false;
  if (aim.zone === "slot" && s.levels[aim.depth + 1]!.openedFrom === aim.slot) return false;
  return inCone(s.headingFrom, disc(s.levels[deepest]!), p);
}

/** Whether the aim rests on the chamber that opened the deepest sub-wheel. */
function onDeepestOpener(s: Intent): boolean {
  const deepest = s.levels.length - 1;
  const aim = s.aim;
  return (
    deepest > 0 &&
    aim.zone === "slot" &&
    aim.depth === deepest - 1 &&
    aim.slot === s.levels[deepest]!.openedFrom
  );
}

function closer(p: Point, than: Point, target: Point): boolean {
  return Math.hypot(p.x - target.x, p.y - target.y) < Math.hypot(than.x - target.x, than.y - target.y);
}

/** The deepest wheel under `p`; otherwise the one `p` is relatively closest to. */
function targetDepth(s: Intent, p: Point): number {
  let best = s.levels.length - 1;
  let bestDistance = Infinity;
  for (let depth = s.levels.length - 1; depth >= 0; depth--) {
    const d = normalizedDistance(disc(s.levels[depth]!), p);
    if (d <= 1) return depth;
    if (d < bestDistance) {
      best = depth;
      bestDistance = d;
    }
  }
  return best;
}

function zoneOf(level: Level, p: Point): Zone {
  return zoneAt(disc(level), level.hubRadius, level.chambers, p);
}

function toAim(depth: number, zone: Zone): Aim {
  return zone.kind === "slot" ? { depth, zone: "slot", slot: zone.slot } : { depth, zone: zone.kind };
}

function disc(level: Level): Disc {
  return { center: level.center, radius: level.radius };
}

/**
 * Move the aim. Deeper cylinders stay open only while the aim rests on the
 * chamber that opened them; pointing anywhere else in a parent closes them.
 */
function setAim(s: Intent, aim: Aim, now: number, byPointer: boolean): Effect[] {
  const prev = s.aim;
  s.aim = aim;
  const armed = s.armed;
  if (armed && !(aim.zone === "slot" && aim.depth === armed.depth && aim.slot === armed.slot)) {
    s.armed = null;
  }

  if (aim.zone === "out") {
    // Overshooting into empty space doesn't tear down what's open.
    s.pending = null;
    return NONE;
  }

  const keepsChild = aim.zone === "slot" && s.levels[aim.depth + 1]?.openedFrom === aim.slot;
  if (!keepsChild) s.levels.splice(aim.depth + 1);

  if (aim.zone !== "slot" || keepsChild || !byPointer) {
    s.pending = null;
    return NONE;
  }
  const item = itemInSlot(s.levels[aim.depth]!, aim.slot);
  if (item?.type !== "group") {
    s.pending = null;
    return NONE;
  }
  const same = prev.zone === "slot" && prev.depth === aim.depth && prev.slot === aim.slot;
  if (same && s.pending) return NONE;
  s.pending = { depth: aim.depth, slot: aim.slot, due: now + HOVER_DELAY_MS };
  return [{ type: "schedule", delayMs: HOVER_DELAY_MS }];
}

/**
 * Run a leaf, or open a group. An item that needs confirming runs only when
 * chosen a second time. From the keyboard, the aim moves into a new cylinder.
 */
function activate(s: Intent, depth: number, slot: number, fromKeyboard: boolean): Effect[] {
  const item = itemInSlot(s.levels[depth]!, slot);
  if (!item) return NONE;
  if (item.type !== "group") {
    const armed = s.armed;
    if (needsConfirmation(item) && !(armed?.depth === depth && armed.slot === slot)) {
      s.armed = { depth, slot, byKey: fromKeyboard };
      return NONE;
    }
    s.armed = null;
    return [item.type === "password" ? { type: "copySecret", id: item.id } : { type: "execute", id: item.id }];
  }

  s.pending = null;
  if (s.levels[depth + 1]?.openedFrom !== slot) openChild(s, depth, slot);
  if (fromKeyboard) {
    s.aim = item.children.length > 0
      ? { depth: depth + 1, zone: "slot", slot: 0 }
      : { depth: depth + 1, zone: "hub" };
  } else {
    s.headingFrom = s.pointer;
  }
  return NONE;
}

function openChild(s: Intent, depth: number, slot: number): void {
  const parent = s.levels[depth]!;
  const item = itemInSlot(parent, slot);
  if (item?.type !== "group") return;
  s.levels.splice(depth + 1);
  const radius = ROOT_RADIUS * SUB_SCALE;
  const placed = placeChild(
    disc(parent),
    slotAngle(slot, parent.chambers),
    radius,
    s.viewport,
    s.levels.map(disc),
  );
  s.levels.push(makeLevel(s, item, placed.center, radius, slot));
}

/** Turn a paged cylinder by one chamber. */
function turn(s: Intent, depth: number, dir: 1 | -1, now: number, byPointer: boolean): Effect[] {
  const level = s.levels[depth]!;
  level.offset += dir;
  level.spinDir = dir;
  level.spinSeq += 1;
  // The items under the aim changed: close what the old item opened and
  // re-run the hover delay for the new one.
  s.levels.splice(depth + 1);
  s.pending = null;
  s.armed = null;
  s.headingFrom = null;
  s.graceUntil = null;
  const aim = s.aim;
  if (aim.depth === depth && aim.zone === "slot") {
    s.aim = { depth, zone: "hub" };
    return setAim(s, aim, now, byPointer);
  }
  return NONE;
}

/** Arrow keys: move the aim to the next or previous chamber. */
function step(s: Intent, dir: 1 | -1, now: number): Effect[] {
  const depth = s.aim.depth;
  const level = s.levels[depth]!;
  const count = level.group.children.length;
  if (count === 0) return NONE;

  if (s.aim.zone !== "slot") {
    const slot = dir > 0 ? 0 : Math.min(count, level.chambers) - 1;
    return setAim(s, { depth, zone: "slot", slot }, now, false);
  }
  const current = s.aim.slot;
  if (isPaged(count, level.chambers)) {
    // Past either end, the cylinder turns instead, so every item is reachable.
    const next = current + dir;
    if (next < 0 || next >= level.chambers) return turn(s, depth, dir, now, false);
    return setAim(s, { depth, zone: "slot", slot: next }, now, false);
  }
  const next = (current + dir + count) % count;
  return setAim(s, { depth, zone: "slot", slot: next }, now, false);
}

/** Backspace: close the deepest open cylinder and aim at the chamber that opened it. */
function back(s: Intent): Effect[] {
  const deepest = s.levels.length - 1;
  if (deepest === 0) return NONE;
  const openedFrom = s.levels[deepest]!.openedFrom!;
  s.levels.splice(deepest);
  s.pending = null;
  s.armed = null;
  s.aim = { depth: deepest - 1, zone: "slot", slot: openedFrom };
  return NONE;
}
