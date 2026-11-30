// The easter egg: hold the main wheel's hub for a second and the cylinder
// is flicked round like a revolver's. It spins whole turns, slowing at a
// steady rate as the bolt drags on it and ticking as each chamber passes
// the bolt, until the bolt catches it where it started, still moving
// (a small overshoot), and it's swung shut: the reload sound.

/** How long the hub is held before the cylinder spins. */
export const REEL_HOLD_MS = 1000;
/** Whole turns, so it stops where it started. */
export const REEL_TURNS = 4;
/** From the flick to the bolt catching. */
export const REEL_MS = 2400;
/** The bolt catches it still moving: it overshoots, then springs back. */
export const CATCH_DEG = 3;
export const CATCH_OUT_MS = 25;
export const CATCH_BACK_MS = 110;
/** The whole motion, from the flick to rest. */
export const REEL_TOTAL_MS = REEL_MS + CATCH_OUT_MS + CATCH_BACK_MS;

/** Of the flick's speed, what's left when the bolt catches it. */
const LEFT = 0.15;
/** Slowing at a steady rate from 1 to `LEFT`, progress is (u − C·u²) / (1 − C). */
const C = (1 - LEFT) / 2;

/**
 * How far round the spin is (0–1) at `u`, the share of `REEL_MS` gone (0–1):
 * fastest at the flick, slowing steadily, still turning when it's caught.
 */
export function reelProgress(u: number): number {
  const t = Math.min(1, Math.max(0, u));
  return (t - C * t * t) / (1 - C);
}

/**
 * When each chamber passes the bolt, in ms after the flick, for a cylinder
 * of `chambers`: closer together at first, further apart as it slows. The
 * last is the catch itself.
 */
export function reelTicks(chambers: number): number[] {
  const count = REEL_TURNS * chambers;
  return Array.from({ length: count }, (_, i) => {
    const progress = (i + 1) / count;
    // reelProgress solved for u.
    const u = (1 - Math.sqrt(1 - 4 * C * (1 - C) * progress)) / (2 * C);
    return u * REEL_MS;
  });
}
