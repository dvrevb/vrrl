import type { Point } from "../shared/types";

/** How long to wait for a pointer event when the cursor position is unknown. */
export const POINTER_WAIT_MS = 50;

export type PlacementSource = "cursor" | "pointer" | "center";

export interface Placement {
  point: Point;
  source: PlacementSource;
}

export interface PlacementInput {
  /** Cursor reported by Rust when the wheel opened, or null when unknown (Wayland). */
  cursor: Point | null;
  /** First pointer position seen inside the overlay since it opened, if any. */
  pointer: Point | null;
  /** Milliseconds since the wheel opened. */
  elapsedMs: number;
  viewport: { width: number; height: number };
}

/**
 * Decide where the wheel is drawn.
 *
 * Returns null while it's still worth waiting for a pointer event. The order
 * is: cursor from Rust, then the first pointer event in the overlay, then the
 * viewport center once `POINTER_WAIT_MS` has passed.
 */
export function resolvePlacement(input: PlacementInput): Placement | null {
  if (input.cursor) return { point: input.cursor, source: "cursor" };
  if (input.pointer) return { point: input.pointer, source: "pointer" };
  if (input.elapsedMs >= POINTER_WAIT_MS) {
    return {
      point: { x: input.viewport.width / 2, y: input.viewport.height / 2 },
      source: "center",
    };
  }
  return null;
}
