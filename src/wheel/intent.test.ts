import { describe, expect, it } from "vitest";
import type { GroupItem, Item, Point } from "../shared/types";
import { CHILD_GAP, REACH, ROOT_RADIUS, SUB_SCALE, slotAngle, slotAtAngle } from "./geometry";
import {
  HEADING_GRACE_MS,
  HOVER_DELAY_MS,
  SCROLL_STEP,
  type Intent,
  aimedItem,
  click,
  key,
  hubAt,
  needsConfirmation,
  openWheel,
  pointerMove,
  release,
  scrollWheel,
  secondary,
  tick,
} from "./intent";

const leaf = (id: string): Item => ({ type: "path", id, label: id, path: "~" });
const group = (id: string, children: Item[]): GroupItem => ({ type: "group", id, label: id, children });

// Root: 4 items on a six-chamber cylinder (chambers 4 and 5 are empty).
//   0: group "a" (a1, a2, a3, group "b" (b1, b2))
//   1: leaf "l1"
//   2: group "p", 12 items, so it spins; its first item is group "p0"
//   3: group "e", empty
const tree = group("root", [
  group("a", [leaf("a1"), leaf("a2"), leaf("a3"), group("b", [leaf("b1"), leaf("b2")])]),
  leaf("l1"),
  group("p", [group("p0", [leaf("p0a")]), ...Array.from({ length: 11 }, (_, i) => leaf(`p${i + 1}`))]),
  group("e", []),
]);

const viewport = { width: 1920, height: 1080 };
const center = { x: 960, y: 540 };
const SUB_RADIUS = ROOT_RADIUS * SUB_SCALE;

/** A point `distance` px from `from` toward chamber `slot` of `chambers`. */
function toward(from: Point, slot: number, chambers: number, distance: number): Point {
  const a = slotAngle(slot, chambers);
  return { x: from.x + Math.cos(a) * distance, y: from.y + Math.sin(a) * distance };
}

function open(): Intent {
  return openWheel(tree, center, viewport);
}

/** Aim at root chamber `slot` and wait out the hover delay. */
function hoverOpen(s: Intent, slot: number, now = 0): void {
  pointerMove(s, toward(center, slot, 6, 100), now);
  tick(s, now + HOVER_DELAY_MS);
}

describe("opening", () => {
  it("starts with the root cylinder, aimed at its hub", () => {
    const s = open();
    expect(s.levels).toHaveLength(1);
    expect(s.levels[0]!.chambers).toBe(6);
    expect(s.aim).toEqual({ depth: 0, zone: "hub" });
  });

  it("keeps the root on screen when opened at a corner", () => {
    const s = openWheel(tree, { x: 0, y: 0 }, viewport);
    expect(s.levels[0]!.center.x).toBeGreaterThanOrEqual(ROOT_RADIUS);
    expect(s.levels[0]!.center.y).toBeGreaterThanOrEqual(ROOT_RADIUS);
  });
});

describe("hovering", () => {
  it("opens a group's sub-wheel once the hover delay has passed", () => {
    const s = open();
    expect(pointerMove(s, toward(center, 0, 6, 100), 1000)).toEqual([
      { type: "schedule", delayMs: HOVER_DELAY_MS },
    ]);

    expect(tick(s, 1000 + HOVER_DELAY_MS - 1)).toEqual([{ type: "schedule", delayMs: 1 }]);
    expect(s.levels).toHaveLength(1);

    tick(s, 1000 + HOVER_DELAY_MS);
    expect(s.levels).toHaveLength(2);
    expect(s.levels[1]!.group.id).toBe("a");
    expect(s.levels[1]!.openedFrom).toBe(0);
  });

  it("places the sub-wheel outward along the chamber's direction", () => {
    const s = open();
    hoverOpen(s, 0);
    const child = s.levels[1]!;
    expect(child.radius).toBe(SUB_RADIUS);
    expect(child.center.x).toBeCloseTo(center.x);
    expect(child.center.y).toBeCloseTo(center.y - (ROOT_RADIUS + CHILD_GAP + SUB_RADIUS));
  });

  it("cancels the delay when the pointer leaves the group first", () => {
    const s = open();
    pointerMove(s, toward(center, 0, 6, 100), 0);
    pointerMove(s, toward(center, 1, 6, 100), 50);
    expect(s.pending).toBeNull();
    tick(s, 500);
    expect(s.levels).toHaveLength(1);
  });

  it("doesn't restart the delay while the pointer stays on the same chamber", () => {
    const s = open();
    pointerMove(s, toward(center, 0, 6, 100), 0);
    expect(pointerMove(s, toward(center, 0, 6, 110), 60)).toEqual([]);
    tick(s, HOVER_DELAY_MS);
    expect(s.levels).toHaveLength(2);
  });

  it("aims at a chamber well beyond the cylinder's edge", () => {
    const s = open();
    pointerMove(s, toward(center, 1, 6, ROOT_RADIUS * 1.5), 0);
    expect(aimedItem(s)?.id).toBe("l1");
  });

  it("aims at nothing in empty space beyond reach", () => {
    const s = open();
    pointerMove(s, toward(center, 1, 6, ROOT_RADIUS * REACH + 5), 0);
    expect(s.aim.zone).toBe("out");
    expect(aimedItem(s)).toBeNull();
  });
});

describe("moving between cylinders", () => {
  it("makes the sub-wheel under the pointer the active one", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, toward(s.levels[1]!.center, 2, 6, 60), 200);
    expect(s.aim).toEqual({ depth: 1, zone: "slot", slot: 2 });
    expect(aimedItem(s)?.id).toBe("a3");
  });

  it("keeps the sub-wheel open when the pointer returns to the chamber that opened it", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, toward(s.levels[1]!.center, 2, 6, 60), 200);
    pointerMove(s, toward(center, 0, 6, 90), 300);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 0 });
    expect(s.levels).toHaveLength(2);
  });

  it("closes the sub-wheel when the pointer moves to another chamber of the parent", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, toward(center, 1, 6, 90), 300);
    expect(s.levels).toHaveLength(1);
  });

  it("closes the sub-wheel when the pointer returns to the parent's hub", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, center, 300);
    expect(s.levels).toHaveLength(1);
  });

  it("keeps open cylinders when the pointer overshoots into empty space", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, { x: center.x, y: 5 }, 300);
    expect(s.levels).toHaveLength(2);
  });

  it("opens a third level without overlapping the root", () => {
    const s = open();
    hoverOpen(s, 0);
    // "b" is the fourth item of "a", so chamber 3: it points back at the root.
    pointerMove(s, toward(s.levels[1]!.center, 3, 6, 60), 200);
    tick(s, 200 + HOVER_DELAY_MS);
    expect(s.levels.map((l) => l.group.id)).toEqual(["root", "a", "b"]);
    const grandchild = s.levels[2]!;
    const fromRoot = Math.hypot(grandchild.center.x - center.x, grandchild.center.y - center.y);
    expect(fromRoot).toBeGreaterThanOrEqual(ROOT_RADIUS + SUB_RADIUS);
  });
});

describe("heading for a sub-wheel that turned away from an edge", () => {
  // Opened against the left edge: "left" (chamber 5, upper left) has no room
  // to its left, so its sub-wheel turns to sit above the root, in line with
  // chamber 0 ("top"). The way there crosses chamber 0's wedge.
  const edgeTree = group("root", [
    group("top", [leaf("t1")]),
    leaf("r1"),
    leaf("r2"),
    leaf("r3"),
    leaf("r4"),
    group("left", [leaf("x1")]),
  ]);

  function openLeft() {
    const s = openWheel(edgeTree, { x: 0, y: 540 }, viewport);
    const root = s.levels[0]!.center;
    const start = toward(root, 5, 6, 100);
    pointerMove(s, start, 0);
    tick(s, HOVER_DELAY_MS);
    const child = s.levels[1]!.center;
    /** A point `t` of the way from where the pointer rested to the sub-wheel's center. */
    const along = (t: number): Point => ({
      x: start.x + (child.x - start.x) * t,
      y: start.y + (child.y - start.y) * t,
    });
    const chamberUnder = (p: Point) => slotAtAngle(Math.atan2(p.y - root.y, p.x - root.x), 6);
    return { s, along, chamberUnder };
  }

  it("sets up the crossing: the sub-wheel sits above the root", () => {
    const { s, along, chamberUnder } = openLeft();
    expect(s.levels.map((l) => l.group.id)).toEqual(["root", "left"]);
    expect(s.levels[1]!.center.x).toBeCloseTo(s.levels[0]!.center.x);
    expect(chamberUnder(along(0.35))).toBe(0);
  });

  it("keeps the sub-wheel open while the pointer crosses another chamber to reach it", () => {
    const { s, along } = openLeft();
    for (let step = 1; step <= 16; step++) {
      pointerMove(s, along(step / 20), HOVER_DELAY_MS + step * 10);
      expect(s.levels.map((l) => l.group.id)).toEqual(["root", "left"]);
    }
    expect(s.aim.depth).toBe(1);
    expect(s.graceUntil).toBeNull();
  });

  it("keeps the opener aimed during the crossing", () => {
    const { s, along } = openLeft();
    expect(pointerMove(s, along(0.35), 200)).toEqual([
      { type: "schedule", delayMs: HEADING_GRACE_MS },
    ]);
    expect(aimedItem(s)?.id).toBe("left");
  });

  it("hands the aim to the chamber under a pointer that stops on the way", () => {
    const { s, along } = openLeft();
    pointerMove(s, along(0.35), 200);
    expect(tick(s, 200 + HEADING_GRACE_MS)).toEqual([
      { type: "schedule", delayMs: HOVER_DELAY_MS },
    ]);
    expect(s.levels).toHaveLength(1);
    expect(aimedItem(s)?.id).toBe("top");
  });

  it("extends the grace while the pointer keeps closing in", () => {
    const { s, along } = openLeft();
    pointerMove(s, along(0.35), 200);
    pointerMove(s, along(0.4), 200 + HEADING_GRACE_MS - 50);
    expect(tick(s, 200 + HEADING_GRACE_MS)).toEqual([{ type: "schedule", delayMs: HEADING_GRACE_MS - 50 }]);
    expect(s.levels).toHaveLength(2);
  });

  it("doesn't extend the grace for a pointer backing away", () => {
    const { s, along } = openLeft();
    pointerMove(s, along(0.35), 200);
    pointerMove(s, along(0.32), 200 + HEADING_GRACE_MS - 50);
    tick(s, 200 + HEADING_GRACE_MS);
    expect(s.levels).toHaveLength(1);
  });

  it("closes the sub-wheel at once for a pointer heading elsewhere", () => {
    const { s } = openLeft();
    pointerMove(s, toward(s.levels[0]!.center, 1, 6, 100), 200);
    expect(s.levels).toHaveLength(1);
    expect(aimedItem(s)?.id).toBe("r1");
  });

  it("acts on what's under a click on the way", () => {
    const { s, along } = openLeft();
    pointerMove(s, along(0.3), 200);
    click(s, along(0.35), 210);
    expect(s.levels.map((l) => l.group.id)).toEqual(["root", "top"]);
  });
});

describe("heading for a sub-wheel from any edge or corner", () => {
  // Six groups, so every chamber opens a sub-wheel.
  const sixGroups = group(
    "root",
    Array.from({ length: 6 }, (_, i) => group(`g${i}`, [leaf(`g${i}a`)])),
  );
  const { width: w, height: h } = viewport;
  const places: [string, Point][] = [
    ["the center", { x: w / 2, y: h / 2 }],
    ["the left edge", { x: 0, y: h / 2 }],
    ["the right edge", { x: w, y: h / 2 }],
    ["the top edge", { x: w / 2, y: 0 }],
    ["the bottom edge", { x: w / 2, y: h }],
    ["the top-left corner", { x: 0, y: 0 }],
    ["the top-right corner", { x: w, y: 0 }],
    ["the bottom-left corner", { x: 0, y: h }],
    ["the bottom-right corner", { x: w, y: h }],
  ];
  const cases = places.flatMap(([where, at]) =>
    Array.from({ length: 6 }, (_, slot): [number, string, Point] => [slot, where, at]),
  );

  it.each(cases)(
    "keeps chamber %i's sub-wheel open on the straight way to it, at %s",
    (slot, _where, at) => {
      const s = openWheel(sixGroups, at, viewport);
      const start = toward(s.levels[0]!.center, slot, 6, 100);
      pointerMove(s, start, 0);
      tick(s, HOVER_DELAY_MS);
      const opened = [`root`, `g${slot}`];
      expect(s.levels.map((l) => l.group.id)).toEqual(opened);

      const child = s.levels[1]!.center;
      for (let step = 1; step <= 20; step++) {
        const t = step / 20;
        const p = { x: start.x + (child.x - start.x) * t, y: start.y + (child.y - start.y) * t };
        pointerMove(s, p, HOVER_DELAY_MS + step * 10);
        expect(s.levels.map((l) => l.group.id)).toEqual(opened);
      }
      expect(s.aim.depth).toBe(1);
    },
  );
});

describe("clicking", () => {
  it("runs a leaf", () => {
    const s = open();
    expect(click(s, toward(center, 1, 6, 100), 0)).toEqual([{ type: "execute", id: "l1" }]);
  });

  it("opens a group straight away", () => {
    const s = open();
    expect(click(s, toward(center, 0, 6, 100), 0)).toEqual([]);
    expect(s.levels).toHaveLength(2);
    expect(s.pending).toBeNull();
  });

  it("does nothing on an empty chamber", () => {
    const s = open();
    expect(click(s, toward(center, 4, 6, 100), 0)).toEqual([]);
    expect(s.levels).toHaveLength(1);
  });

  it("opens Settings from the root's hub", () => {
    const s = open();
    expect(click(s, center, 0)).toEqual([{ type: "openSettings" }]);
  });

  it("does nothing in a sub-wheel's hub", () => {
    const s = open();
    hoverOpen(s, 0);
    expect(click(s, s.levels[1]!.center, 300)).toEqual([]);
  });

  it("closes the wheel on a click in empty space", () => {
    const s = open();
    expect(click(s, { x: 5, y: 5 }, 0)).toEqual([{ type: "close" }]);
  });

  it("aims where the click is, even after the keyboard moved the aim", () => {
    const s = open();
    pointerMove(s, toward(center, 1, 6, 100), 0);
    key(s, "ArrowRight", 10);
    expect(click(s, toward(center, 1, 6, 101), 20)).toEqual([{ type: "execute", id: "l1" }]);
  });
});

describe("letting go of a held mouse button", () => {
  it("runs the leaf under the pointer", () => {
    const s = open();
    pointerMove(s, toward(center, 1, 6, 100), 0);
    expect(release(s, 50)).toEqual([{ type: "execute", id: "l1" }]);
  });

  it("runs a leaf in a sub-wheel the hold opened", () => {
    const s = open();
    hoverOpen(s, 0);
    pointerMove(s, toward(s.levels[1]!.center, 2, 6, 60), 200);
    expect(release(s, 250)).toEqual([{ type: "execute", id: "a3" }]);
  });

  it("opens a group let go over before its hover delay, and stays open", () => {
    const s = open();
    pointerMove(s, toward(center, 0, 6, 100), 0);
    expect(release(s, 50)).toEqual([]);
    expect(s.levels).toHaveLength(2);
  });

  it("stays open when the pointer never moved", () => {
    const s = open();
    expect(release(s, 50)).toEqual([]);
    expect(s.levels).toHaveLength(1);
  });

  it("stays open over the root's hub instead of opening Settings", () => {
    const s = open();
    pointerMove(s, { x: center.x + 10, y: center.y }, 0);
    expect(release(s, 50)).toEqual([]);
  });

  it("closes when let go in empty space", () => {
    const s = open();
    pointerMove(s, { x: 5, y: 5 }, 0);
    expect(release(s, 50)).toEqual([{ type: "close" }]);
  });

  it("asks again before shutting down", () => {
    const power = group("root", [{ type: "system", id: "off", label: "Shut down", action: "shutdown" }]);
    const s = openWheel(power, center, viewport);
    pointerMove(s, toward(center, 0, s.levels[0]!.chambers, 100), 0);
    expect(release(s, 50)).toEqual([]);
    expect(s.armed).toEqual({ depth: 0, slot: 0, byKey: false });
  });

  it("copies a password through Rust", () => {
    const vault = group("root", [{ type: "password", id: "bank", label: "Bank", secretRef: "r1" }]);
    const s = openWheel(vault, center, viewport);
    pointerMove(s, toward(center, 0, s.levels[0]!.chambers, 100), 0);
    expect(release(s, 50)).toEqual([{ type: "copySecret", id: "bank" }]);
  });
});

describe("scrolling", () => {
  function openPaged(): Intent {
    const s = open();
    click(s, toward(center, 2, 6, 100), 0);
    pointerMove(s, s.levels[1]!.center, 10);
    return s;
  }

  it("turns a cylinder with more items than chambers by one chamber per step", () => {
    const s = openPaged();
    const paged = s.levels[1]!;
    expect(paged.chambers).toBe(8);

    scrollWheel(s, SCROLL_STEP / 2, paged.center, 20);
    expect(paged.offset).toBe(0);
    scrollWheel(s, SCROLL_STEP / 2, paged.center, 30);
    expect(paged.offset).toBe(1);
    expect(paged.spinDir).toBe(1);
    expect(paged.spinSeq).toBe(1);
  });

  it("turns only one chamber for a large single delta", () => {
    const s = openPaged();
    scrollWheel(s, SCROLL_STEP * 3, s.levels[1]!.center, 20);
    expect(s.levels[1]!.offset).toBe(1);
  });

  it("starts over when the scroll direction changes", () => {
    const s = openPaged();
    const paged = s.levels[1]!;
    scrollWheel(s, SCROLL_STEP - 1, paged.center, 20);
    scrollWheel(s, -1, paged.center, 30);
    expect(s.scroll).toBe(-1);
    expect(paged.offset).toBe(0);
  });

  it("ignores scrolling over a cylinder that doesn't need to turn", () => {
    const s = open();
    scrollWheel(s, SCROLL_STEP * 2, center, 0);
    expect(s.levels[0]!.offset).toBe(0);
  });

  it("closes a sub-wheel opened from the cylinder that turned", () => {
    const s = openPaged();
    const paged = s.levels[1]!;
    const onP0 = toward(paged.center, 0, 8, 60);
    pointerMove(s, onP0, 20);
    tick(s, 20 + HOVER_DELAY_MS);
    expect(s.levels.map((l) => l.group.id)).toEqual(["root", "p", "p0"]);

    scrollWheel(s, SCROLL_STEP, onP0, 200);
    expect(s.levels).toHaveLength(2);
    expect(aimedItem(s)?.id).toBe("p1");
  });

  it("re-runs the hover delay for a group that turns under the pointer", () => {
    const s = openPaged();
    const paged = s.levels[1]!;
    const onSlot1 = toward(paged.center, 1, 8, 60);
    pointerMove(s, onSlot1, 20);
    expect(aimedItem(s)?.id).toBe("p1");
    // Turning back by one brings group "p0" under the pointer.
    expect(scrollWheel(s, -SCROLL_STEP, onSlot1, 30)).toEqual([
      { type: "schedule", delayMs: HOVER_DELAY_MS },
    ]);
    expect(aimedItem(s)?.id).toBe("p0");
  });
});

describe("keyboard", () => {
  it("closes on Escape", () => {
    expect(key(open(), "Escape", 0)).toEqual([{ type: "close" }]);
  });

  it("runs a leaf by its chamber number", () => {
    expect(key(open(), "2", 0)).toEqual([{ type: "execute", id: "l1" }]);
  });

  it("ignores numbers past the last chamber", () => {
    const s = open();
    expect(key(s, "7", 0)).toEqual([]);
    expect(s.aim).toEqual({ depth: 0, zone: "hub" });
  });

  it("opens a group by number and moves into it", () => {
    const s = open();
    key(s, "1", 0);
    expect(s.levels).toHaveLength(2);
    expect(s.aim).toEqual({ depth: 1, zone: "slot", slot: 0 });
  });

  it("aims at an empty group's hub when moving into it", () => {
    const s = open();
    key(s, "4", 0);
    expect(s.levels[1]!.group.id).toBe("e");
    expect(s.aim).toEqual({ depth: 1, zone: "hub" });
  });

  it("goes back up a level on Backspace", () => {
    const s = open();
    key(s, "1", 0);
    key(s, "Backspace", 10);
    expect(s.levels).toHaveLength(1);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 0 });
  });

  it("moves between filled chambers with the arrows, wrapping around", () => {
    const s = open();
    key(s, "ArrowRight", 0);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 0 });
    key(s, "ArrowLeft", 10);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 3 });
    key(s, "ArrowDown", 20);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 0 });
  });

  it("doesn't open a sub-wheel just because an arrow landed on a group", () => {
    const s = open();
    key(s, "ArrowRight", 0);
    expect(tick(s, 1000)).toEqual([]);
    expect(s.levels).toHaveLength(1);
    key(s, "Enter", 1000);
    expect(s.levels).toHaveLength(2);
  });

  it("turns a paged cylinder when the arrows run past its last chamber", () => {
    const s = open();
    key(s, "3", 0);
    const paged = s.levels[1]!;
    for (let i = 0; i < 7; i++) key(s, "ArrowRight", i);
    expect(s.aim).toEqual({ depth: 1, zone: "slot", slot: 7 });
    key(s, "ArrowRight", 10);
    expect(paged.offset).toBe(1);
    expect(s.aim).toEqual({ depth: 1, zone: "slot", slot: 7 });
    expect(aimedItem(s)?.id).toBe("p8");
  });

  it("isn't overridden by a pointer that barely moved", () => {
    const s = open();
    pointerMove(s, toward(center, 1, 6, 100), 0);
    key(s, "ArrowRight", 10);
    const keyboardAim = s.aim;
    pointerMove(s, toward(center, 1, 6, 101), 20);
    expect(s.aim).toEqual(keyboardAim);
  });
});

describe("confirming", () => {
  // 0: Shut down (asks first), 1: Lock (runs at once), 2: a leaf.
  const power = group("root", [
    { type: "system", id: "off", label: "Shut down", action: "shutdown" },
    { type: "system", id: "lock", label: "Lock", action: "lock" },
    leaf("x"),
  ]);
  const openPower = () => openWheel(power, center, viewport);
  const at = (s: Intent, slot: number, distance = 100) => toward(center, slot, s.levels[0]!.chambers, distance);

  it("asks for sleep, restart, shutdown and emptying the trash only", () => {
    const action = (act: "sleep" | "restart" | "emptyTrash" | "mute") =>
      needsConfirmation({ type: "system", id: act, label: act, action: act });
    expect(needsConfirmation(power.children[0]!)).toBe(true);
    expect(action("sleep")).toBe(true);
    expect(action("restart")).toBe(true);
    expect(action("emptyTrash")).toBe(true);
    expect(needsConfirmation(power.children[1]!)).toBe(false);
    expect(action("mute")).toBe(false);
    expect(needsConfirmation(leaf("x"))).toBe(false);
  });

  it("runs a shutdown on the second click", () => {
    const s = openPower();
    expect(click(s, at(s, 0), 0)).toEqual([]);
    expect(s.armed).toEqual({ depth: 0, slot: 0, byKey: false });
    expect(click(s, at(s, 0), 500)).toEqual([{ type: "execute", id: "off" }]);
    expect(s.armed).toBeNull();
  });

  it("runs other actions on the first click", () => {
    const s = openPower();
    expect(click(s, at(s, 1), 0)).toEqual([{ type: "execute", id: "lock" }]);
  });

  it("stays armed while the pointer moves within the chamber", () => {
    const s = openPower();
    click(s, at(s, 0), 0);
    pointerMove(s, at(s, 0, 110), 100);
    expect(click(s, at(s, 0, 110), 200)).toEqual([{ type: "execute", id: "off" }]);
  });

  it("forgets the first click once the aim moves away", () => {
    const s = openPower();
    click(s, at(s, 0), 0);
    pointerMove(s, at(s, 2), 100);
    expect(s.armed).toBeNull();
    pointerMove(s, at(s, 0), 200);
    expect(click(s, at(s, 0), 300)).toEqual([]);
  });

  it("confirms from the keyboard with the same number or Enter", () => {
    const s = openPower();
    expect(key(s, "1", 0)).toEqual([]);
    expect(s.armed).toEqual({ depth: 0, slot: 0, byKey: true });
    expect(key(s, "1", 100)).toEqual([{ type: "execute", id: "off" }]);

    key(s, "1", 200);
    expect(key(s, "Enter", 300)).toEqual([{ type: "execute", id: "off" }]);
  });

  it("forgets the first press when another chamber is chosen", () => {
    const s = openPower();
    key(s, "1", 0);
    key(s, "ArrowRight", 100);
    key(s, "ArrowLeft", 200);
    expect(key(s, "Enter", 300)).toEqual([]);
  });
});

describe("passwords", () => {
  // 0: a password with a user name, 1: one without, 2: a leaf.
  const vault = group("root", [
    { type: "password", id: "bank", label: "Bank", username: "ada", secretRef: "r1" },
    { type: "password", id: "router", label: "Router", username: "  ", secretRef: "r2" },
    leaf("x"),
  ]);
  const openVault = () => openWheel(vault, center, viewport);
  const at = (s: Intent, slot: number) => toward(center, slot, s.levels[0]!.chambers, 100);

  it("copies a password on click or key, through Rust", () => {
    expect(click(openVault(), at(openVault(), 0), 0)).toEqual([{ type: "copySecret", id: "bank" }]);
    expect(key(openVault(), "2", 0)).toEqual([{ type: "copySecret", id: "router" }]);
  });

  it("copies the user name on a right-click", () => {
    const s = openVault();
    expect(secondary(s, at(s, 0), 0)).toEqual([{ type: "copyUsername", id: "bank" }]);
    expect(s.aim).toEqual({ depth: 0, zone: "slot", slot: 0 });
  });

  it("copies the aimed password's user name with Shift+Enter", () => {
    const s = openVault();
    key(s, "ArrowRight", 0);
    expect(secondary(s, null, 100)).toEqual([{ type: "copyUsername", id: "bank" }]);
  });

  it("does nothing else on a right-click", () => {
    const s = openVault();
    expect(secondary(s, at(s, 1), 0)).toEqual([]);
    expect(secondary(s, at(s, 2), 0)).toEqual([]);
    expect(secondary(s, null, 0)).toEqual([]);
  });
});

describe("hubAt", () => {
  it("finds the root's hub at its center, before the pointer has moved", () => {
    const s = open();
    expect(hubAt(s, center)).toBe(0);
    expect(hubAt(s, { x: center.x + 20, y: center.y - 20 })).toBe(0);
  });

  it("finds no hub on a chamber or in the space around the wheel", () => {
    const s = open();
    expect(hubAt(s, toward(center, 1, 6, 100))).toBeNull();
    expect(hubAt(s, { x: 100, y: 100 })).toBeNull();
  });

  it("finds a sub-wheel's hub by its depth", () => {
    const s = open();
    hoverOpen(s, 0);
    expect(s.levels).toHaveLength(2);
    expect(hubAt(s, s.levels[1]!.center)).toBe(1);
  });
});
