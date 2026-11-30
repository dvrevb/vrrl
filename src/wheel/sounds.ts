// Which sounds a change on the wheel makes: a cylinder locking in as it
// appears (the root, or a sub-wheel), and a tick as one turns. Choosing an
// item (the hammer) is an effect of its own, played by Wheel.svelte.

import type { Sound } from "../shared/sound";
import type { Level } from "./intent";

/** The open cylinders as last heard: each one's turn count, by its key. */
export type Heard = ReadonlyMap<number, number>;

/**
 * The sounds `levels` (the open cylinders, root first) make since `heard`,
 * and what's heard now. A cylinder whose key is new has just opened, since
 * every opening gets a new key; one whose turn count moved has turned.
 */
export function listen(
  heard: Heard,
  levels: readonly Pick<Level, "key" | "spinSeq">[],
): { sounds: Sound[]; heard: Map<number, number> } {
  const sounds: Sound[] = [];
  const now = new Map<number, number>();
  levels.forEach((level, depth) => {
    const turns = heard.get(level.key);
    if (turns === undefined) sounds.push(depth === 0 ? "lock" : "subLock");
    else if (turns !== level.spinSeq) sounds.push("tick");
    now.set(level.key, level.spinSeq);
  });
  return { sounds, heard: now };
}
