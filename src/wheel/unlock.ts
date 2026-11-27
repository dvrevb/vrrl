// Where the master-password plate goes when a locked password is chosen.
// A hub is too small for a field (90 px on the root, 67 on a sub-wheel),
// so the plate hangs beside the cylinder that holds the password: under
// it, else over it, else to its right or left, wherever it's on screen and
// clear of the other open cylinders.

import type { Point } from "../shared/types";
import type { Disc, Size } from "./geometry";

export const PLATE_WIDTH = 248;
/** The tallest plate: no vault yet, with two lines of text and a button. */
export const PLATE_HEIGHT = 120;
/** Between the cylinder's rim and the plate. */
const GAP = 14;
/** Kept clear at the screen's edges. */
const MARGIN = 8;

export interface PlatePlacement {
  /** The plate's top-left corner. */
  x: number;
  y: number;
  /** Over the cylinder rather than under or beside it. */
  above: boolean;
}

interface Rect {
  x: number;
  y: number;
}

export function placePlate(center: Point, radius: number, viewport: Size, others: Disc[] = []): PlatePlacement {
  const centredX = center.x - PLATE_WIDTH / 2;
  const besideY = center.y - PLATE_HEIGHT / 2;
  const candidates: (Rect & { above: boolean })[] = [
    { x: centredX, y: center.y + radius + GAP, above: false },
    { x: centredX, y: center.y - radius - GAP - PLATE_HEIGHT, above: true },
    { x: center.x + radius + GAP, y: besideY, above: false },
    { x: center.x - radius - GAP - PLATE_WIDTH, y: besideY, above: false },
  ];
  // Under or over may slide sideways to stay on screen; beside may slide up or down.
  const onScreen = candidates.map((c, i) => (i < 2 ? { ...c, x: clampX(c.x, viewport) } : { ...c, y: clampY(c.y, viewport) }));
  const fits = (c: Rect) => inside(c, viewport) && others.every((disc) => !overlaps(c, disc));
  return onScreen.find(fits) ?? onScreen.find((c) => inside(c, viewport)) ?? fallback(center, viewport);
}

function clampX(x: number, viewport: Size): number {
  return Math.min(Math.max(x, MARGIN), Math.max(MARGIN, viewport.width - PLATE_WIDTH - MARGIN));
}

function clampY(y: number, viewport: Size): number {
  return Math.min(Math.max(y, MARGIN), Math.max(MARGIN, viewport.height - PLATE_HEIGHT - MARGIN));
}

function inside(r: Rect, viewport: Size): boolean {
  return (
    r.x >= MARGIN &&
    r.y >= MARGIN &&
    r.x + PLATE_WIDTH <= viewport.width - MARGIN &&
    r.y + PLATE_HEIGHT <= viewport.height - MARGIN
  );
}

/** Whether the plate at `r` would cover part of `disc` (its rim, plus a little air). */
function overlaps(r: Rect, disc: Disc): boolean {
  const nearestX = Math.min(Math.max(disc.center.x, r.x), r.x + PLATE_WIDTH);
  const nearestY = Math.min(Math.max(disc.center.y, r.y), r.y + PLATE_HEIGHT);
  return Math.hypot(disc.center.x - nearestX, disc.center.y - nearestY) < disc.radius + GAP / 2;
}

/** No room anywhere (a tiny screen): under it, as far down as fits. */
function fallback(center: Point, viewport: Size): PlatePlacement {
  return { x: clampX(center.x - PLATE_WIDTH / 2, viewport), y: clampY(Infinity, viewport), above: false };
}
