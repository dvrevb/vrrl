// Pure layout math for the wheel. Angles are in radians, measured the way
// `Math.atan2(dy, dx)` does in screen coordinates (y grows downward), so
// increasing angles turn clockwise. Chamber 0 sits at twelve o'clock.

import type { Point } from "../shared/types";

export interface Size {
  width: number;
  height: number;
}

export interface Disc {
  center: Point;
  radius: number;
}

/** Outer radius of the root cylinder, in CSS pixels. */
export const ROOT_RADIUS = 150;
/** Sub-wheels at every depth are this fraction of the root's size. */
export const SUB_SCALE = 0.75;
/** Hub radius as a fraction of the outer radius. */
export const HUB_RATIO = 0.3;
/** Angle selection reaches this many radii from a wheel's center. Beyond it is empty space. */
export const REACH = 1.9;
/** Space between a wheel and the sub-wheel it opens. */
export const CHILD_GAP = 14;
/** Wheels keep this far from the screen edge. */
export const EDGE_MARGIN = 12;
export const MIN_CHAMBERS = 6;
export const MAX_CHAMBERS = 8;

const TAU = Math.PI * 2;

/** A six-shooter by default; 7 or 8 chambers when needed; 8 and spinning beyond that. */
export function chamberCount(itemCount: number): number {
  return Math.min(MAX_CHAMBERS, Math.max(MIN_CHAMBERS, itemCount));
}

export function isPaged(itemCount: number, chambers: number): boolean {
  return itemCount > chambers;
}

/** The angle of chamber `slot`'s center. */
export function slotAngle(slot: number, chambers: number): number {
  return -Math.PI / 2 + (slot * TAU) / chambers;
}

/** The chamber whose wedge contains `angle`. */
export function slotAtAngle(angle: number, chambers: number): number {
  const step = TAU / chambers;
  const fromTop = angle + Math.PI / 2;
  return mod(Math.round(fromTop / step), chambers);
}

/**
 * Which item index sits in chamber `slot`. A paged cylinder shows its items
 * as a ring that `offset` turns; otherwise slots past the last item are
 * empty chambers (null).
 */
export function itemIndexAt(
  slot: number,
  offset: number,
  itemCount: number,
  chambers: number,
): number | null {
  if (isPaged(itemCount, chambers)) return mod(offset + slot, itemCount);
  return slot < itemCount ? slot : null;
}

export type Zone =
  | { kind: "hub" }
  | { kind: "slot"; slot: number }
  | { kind: "out" };

/** What the pointer aims at relative to one wheel. */
export function zoneAt(disc: Disc, hubRadius: number, chambers: number, p: Point): Zone {
  const dx = p.x - disc.center.x;
  const dy = p.y - disc.center.y;
  const distance = Math.hypot(dx, dy);
  if (distance <= hubRadius) return { kind: "hub" };
  if (distance > disc.radius * REACH) return { kind: "out" };
  return { kind: "slot", slot: slotAtAngle(Math.atan2(dy, dx), chambers) };
}

/** Distance from the disc's center in units of its radius. */
export function normalizedDistance(disc: Disc, p: Point): number {
  return Math.hypot(p.x - disc.center.x, p.y - disc.center.y) / disc.radius;
}

/**
 * Whether `p` lies in the cone of directions from `apex` that reach `disc`:
 * where a pointer setting out from `apex` passes on its way to the disc.
 */
export function inCone(apex: Point, disc: Disc, p: Point): boolean {
  const cx = disc.center.x - apex.x;
  const cy = disc.center.y - apex.y;
  const distance = Math.hypot(cx, cy);
  if (distance <= disc.radius) return true;
  const px = p.x - apex.x;
  const py = p.y - apex.y;
  const length = Math.hypot(px, py);
  if (length === 0) return false;
  const cos = (cx * px + cy * py) / (distance * length);
  return cos >= Math.sqrt(1 - (disc.radius / distance) ** 2);
}

export interface ChamberLayout {
  /** Distance from the wheel's center to each chamber's center. */
  ring: number;
  /** Cartridge head radius. */
  head: number;
  /** Chamber mouth radius (the dark ring around a cartridge). */
  bore: number;
  /** Primer radius, where the icon sits. */
  primer: number;
}

export function chamberLayout(radius: number, chambers: number): ChamberLayout {
  const ring = radius * 0.62;
  const head = Math.min(ring * Math.sin(Math.PI / chambers) - radius * 0.035, radius * 0.23);
  return { ring, head, bore: head + radius * 0.02, primer: head * 0.62 };
}

/** Flutes are cut into the cylinder's edge between chambers. */
export function fluteLayout(radius: number): { distance: number; radius: number } {
  return { distance: radius * 1.06, radius: radius * 0.2 };
}

/**
 * SVG path of the cylinder's face: a circle of `radius` around the origin
 * with a concave flute cut between each pair of chambers.
 */
export function cylinderOutline(radius: number, chambers: number): string {
  const flute = fluteLayout(radius);
  // Half the angle, seen from the center, that each flute removes from the rim.
  const cut = Math.acos(
    (radius ** 2 + flute.distance ** 2 - flute.radius ** 2) / (2 * radius * flute.distance),
  );
  const step = TAU / chambers;
  const fluteAngle = (k: number) => slotAngle(k, chambers) + step / 2;
  const at = (angle: number) =>
    `${fmt(radius * Math.cos(angle))} ${fmt(radius * Math.sin(angle))}`;

  let d = `M${at(fluteAngle(0) + cut)}`;
  for (let k = 1; k <= chambers; k++) {
    const a = fluteAngle(k);
    // Along the rim (clockwise), then back in along the flute (concave).
    d += `A${fmt(radius)} ${fmt(radius)} 0 0 1 ${at(a - cut)}`;
    d += `A${fmt(flute.radius)} ${fmt(flute.radius)} 0 0 0 ${at(a + cut)}`;
  }
  return `${d}Z`;
}

/** Move a disc's center so the whole disc stays on screen. */
export function clampDisc(center: Point, radius: number, viewport: Size): Point {
  return {
    x: clampAxis(center.x, radius, viewport.width),
    y: clampAxis(center.y, radius, viewport.height),
  };
}

export interface ChildPlacement {
  center: Point;
  /** The direction actually used, after any turn away from a screen edge. */
  angle: number;
}

const TURN_STEP = Math.PI / 12;
const MAX_TURNS = 12;

/**
 * Place a sub-wheel outward from its parent along `angle`. Near a screen
 * edge, or where it would overlap another open wheel, the direction turns
 * toward the screen center in 15° steps until the sub-wheel fits. If no
 * direction fits, the preferred spot is clamped onto the screen.
 */
export function placeChild(
  parent: Disc,
  angle: number,
  radius: number,
  viewport: Size,
  others: Disc[],
): ChildPlacement {
  const distance = parent.radius + CHILD_GAP + radius;
  const centerAt = (a: number): Point => ({
    x: parent.center.x + Math.cos(a) * distance,
    y: parent.center.y + Math.sin(a) * distance,
  });
  const fits = (c: Point) =>
    insideViewport(c, radius, viewport) &&
    others.every(
      (o) => Math.hypot(c.x - o.center.x, c.y - o.center.y) >= o.radius + radius + CHILD_GAP / 2,
    );

  // Turn first in whichever direction heads toward the screen center.
  const toCenter = Math.atan2(
    viewport.height / 2 - parent.center.y,
    viewport.width / 2 - parent.center.x,
  );
  const first = Math.sin(toCenter - angle) >= 0 ? 1 : -1;

  for (let turn = 0; turn <= MAX_TURNS; turn++) {
    for (const sign of turn === 0 ? [1] : [first, -first]) {
      const a = angle + sign * turn * TURN_STEP;
      const center = centerAt(a);
      if (fits(center)) return { center, angle: a };
    }
  }
  return { center: clampDisc(centerAt(angle), radius, viewport), angle };
}

function insideViewport(c: Point, radius: number, viewport: Size): boolean {
  const r = radius + EDGE_MARGIN;
  return c.x - r >= 0 && c.y - r >= 0 && c.x + r <= viewport.width && c.y + r <= viewport.height;
}

function clampAxis(value: number, radius: number, length: number): number {
  const min = radius + EDGE_MARGIN;
  const max = length - radius - EDGE_MARGIN;
  if (min > max) return length / 2;
  return Math.min(max, Math.max(min, value));
}

function mod(n: number, m: number): number {
  return ((n % m) + m) % m;
}

function fmt(n: number): string {
  return (Math.round(n * 100) / 100).toString();
}
