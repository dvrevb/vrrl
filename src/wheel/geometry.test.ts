import { describe, expect, it } from "vitest";
import {
  CHILD_GAP,
  EDGE_MARGIN,
  REACH,
  chamberCount,
  chamberLayout,
  clampDisc,
  cylinderOutline,
  inCone,
  itemIndexAt,
  placeChild,
  slotAngle,
  slotAtAngle,
  zoneAt,
} from "./geometry";

const DEG = Math.PI / 180;
const viewport = { width: 1920, height: 1080 };

describe("chamberCount", () => {
  it("uses six chambers for six or fewer items", () => {
    expect(chamberCount(0)).toBe(6);
    expect(chamberCount(4)).toBe(6);
    expect(chamberCount(6)).toBe(6);
  });

  it("grows to eight, then stays at eight", () => {
    expect(chamberCount(7)).toBe(7);
    expect(chamberCount(8)).toBe(8);
    expect(chamberCount(30)).toBe(8);
  });
});

describe("slotAtAngle", () => {
  it("puts chamber 0 at twelve o'clock and counts clockwise", () => {
    expect(slotAtAngle(-90 * DEG, 6)).toBe(0);
    expect(slotAtAngle(-30 * DEG, 6)).toBe(1);
    expect(slotAtAngle(90 * DEG, 6)).toBe(3);
    expect(slotAtAngle(150 * DEG, 6)).toBe(4);
  });

  it("splits wedges halfway between chambers", () => {
    // Chambers 0 and 1 of six are at -90° and -30°; the boundary is -60°.
    expect(slotAtAngle(-61 * DEG, 6)).toBe(0);
    expect(slotAtAngle(-59 * DEG, 6)).toBe(1);
  });

  it("wraps the wedge that straddles twelve o'clock", () => {
    // Chamber 7 of eight is at -135°; just left of twelve is still chamber 0.
    expect(slotAtAngle(-100 * DEG, 8)).toBe(0);
    expect(slotAtAngle(-115 * DEG, 8)).toBe(7);
    expect(slotAtAngle(250 * DEG, 8)).toBe(0);
  });

  it("is the inverse of slotAngle", () => {
    for (let slot = 0; slot < 8; slot++) {
      expect(slotAtAngle(slotAngle(slot, 8), 8)).toBe(slot);
    }
  });
});

describe("itemIndexAt", () => {
  it("leaves chambers past the last item empty", () => {
    expect(itemIndexAt(0, 0, 4, 6)).toBe(0);
    expect(itemIndexAt(3, 0, 4, 6)).toBe(3);
    expect(itemIndexAt(4, 0, 4, 6)).toBeNull();
  });

  it("turns a paged cylinder's items as a ring", () => {
    // 12 items on 8 chambers, turned by 2: chamber 0 shows item 2.
    expect(itemIndexAt(0, 2, 12, 8)).toBe(2);
    expect(itemIndexAt(7, 6, 12, 8)).toBe(1);
    expect(itemIndexAt(0, -1, 12, 8)).toBe(11);
  });
});

describe("zoneAt", () => {
  const disc = { center: { x: 500, y: 500 }, radius: 150 };

  it("reports the hub inside the hub radius", () => {
    expect(zoneAt(disc, 45, 6, { x: 510, y: 490 })).toEqual({ kind: "hub" });
  });

  it("selects by angle beyond the disc, within reach", () => {
    expect(zoneAt(disc, 45, 6, { x: 500, y: 300 })).toEqual({ kind: "slot", slot: 0 });
    expect(zoneAt(disc, 45, 6, { x: 500, y: 700 })).toEqual({ kind: "slot", slot: 3 });
  });

  it("reports empty space beyond reach", () => {
    const far = { x: 500 + 150 * REACH + 1, y: 500 };
    expect(zoneAt(disc, 45, 6, far)).toEqual({ kind: "out" });
  });
});

describe("inCone", () => {
  // A disc of radius 100 at distance 200: the cone's half-angle is 30°.
  const apex = { x: 0, y: 0 };
  const disc = { center: { x: 200, y: 0 }, radius: 100 };
  const at = (deg: number, distance = 50) => ({
    x: Math.cos(deg * DEG) * distance,
    y: Math.sin(deg * DEG) * distance,
  });

  it("takes in directions that reach the disc", () => {
    expect(inCone(apex, disc, at(0))).toBe(true);
    expect(inCone(apex, disc, at(29))).toBe(true);
    expect(inCone(apex, disc, at(-29))).toBe(true);
  });

  it("leaves out directions that pass the disc by", () => {
    expect(inCone(apex, disc, at(31))).toBe(false);
    expect(inCone(apex, disc, at(-31))).toBe(false);
    expect(inCone(apex, disc, at(180))).toBe(false);
  });

  it("doesn't count a pointer that hasn't left the apex", () => {
    expect(inCone(apex, disc, apex)).toBe(false);
  });

  it("takes in everything when the apex is inside the disc", () => {
    expect(inCone({ x: 150, y: 0 }, disc, { x: 0, y: 0 })).toBe(true);
  });
});

describe("chamberLayout", () => {
  it.each([6, 7, 8])("keeps %i chambers clear of each other, the hub and the rim", (n) => {
    const radius = 150;
    const { ring, bore } = chamberLayout(radius, n);
    const between = 2 * ring * Math.sin(Math.PI / n);
    expect(between).toBeGreaterThan(2 * bore);
    expect(ring - bore).toBeGreaterThan(radius * 0.3);
    expect(ring + bore).toBeLessThan(radius);
  });
});

describe("cylinderOutline", () => {
  it("draws one rim arc and one flute per chamber", () => {
    const path = cylinderOutline(150, 6);
    expect(path.startsWith("M")).toBe(true);
    expect(path.endsWith("Z")).toBe(true);
    expect(path.match(/A/g)).toHaveLength(12);
  });
});

describe("clampDisc", () => {
  it("keeps a disc near a corner fully on screen", () => {
    expect(clampDisc({ x: 5, y: 1075 }, 150, viewport)).toEqual({
      x: 150 + EDGE_MARGIN,
      y: 1080 - 150 - EDGE_MARGIN,
    });
  });

  it("leaves a disc that already fits alone", () => {
    expect(clampDisc({ x: 900, y: 500 }, 150, viewport)).toEqual({ x: 900, y: 500 });
  });

  it("centers a disc larger than the screen", () => {
    expect(clampDisc({ x: 10, y: 10 }, 150, { width: 200, height: 200 })).toEqual({ x: 100, y: 100 });
  });
});

describe("placeChild", () => {
  const distance = 150 + CHILD_GAP + 112.5;

  it("places the sub-wheel outward along the chamber's angle", () => {
    const parent = { center: { x: 960, y: 540 }, radius: 150 };
    const placed = placeChild(parent, 0, 112.5, viewport, [parent]);
    expect(placed.angle).toBe(0);
    expect(placed.center.x).toBeCloseTo(960 + distance);
    expect(placed.center.y).toBeCloseTo(540);
  });

  it("turns toward the screen center near an edge", () => {
    // Parent near the right edge, chamber pointing right: no room there.
    const parent = { center: { x: 1700, y: 300 }, radius: 150 };
    const placed = placeChild(parent, 0, 112.5, viewport, [parent]);
    expect(placed.angle).not.toBe(0);
    // Screen center is below-left, so it turns clockwise (downward).
    expect(placed.angle).toBeGreaterThan(0);
    expect(placed.center.x + 112.5 + EDGE_MARGIN).toBeLessThanOrEqual(1920);
  });

  it("turns away from another open wheel it would overlap", () => {
    const grandparent = { center: { x: 600, y: 540 }, radius: 150 };
    const parent = { center: { x: 600 + 150 + CHILD_GAP + 112.5, y: 540 }, radius: 112.5 };
    // Pointing straight back at the grandparent.
    const placed = placeChild(parent, Math.PI, 112.5, viewport, [grandparent, parent]);
    const gap = Math.hypot(
      placed.center.x - grandparent.center.x,
      placed.center.y - grandparent.center.y,
    );
    expect(gap).toBeGreaterThanOrEqual(150 + 112.5 + CHILD_GAP / 2);
  });

  it("clamps onto the screen when no direction fits", () => {
    const tiny = { width: 400, height: 400 };
    const parent = { center: { x: 200, y: 200 }, radius: 150 };
    const placed = placeChild(parent, 0, 112.5, tiny, [parent]);
    expect(placed.angle).toBe(0);
    expect(placed.center.x).toBeLessThanOrEqual(400 - 112.5 - EDGE_MARGIN);
  });
});
