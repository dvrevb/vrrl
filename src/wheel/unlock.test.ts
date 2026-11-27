import { describe, expect, it } from "vitest";
import { PLATE_HEIGHT, PLATE_WIDTH, placePlate } from "./unlock";

const screen = { width: 1920, height: 1080 };

describe("placePlate", () => {
  it("hangs the plate centred under the cylinder", () => {
    expect(placePlate({ x: 960, y: 400 }, 150, screen)).toEqual({
      x: 960 - PLATE_WIDTH / 2,
      y: 400 + 150 + 14,
      above: false,
    });
  });

  it("puts it over the cylinder where the screen ends below", () => {
    const placed = placePlate({ x: 960, y: 1000 }, 112.5, screen);
    expect(placed.above).toBe(true);
    expect(placed.y).toBe(1000 - 112.5 - 14 - PLATE_HEIGHT);
  });

  it("keeps clear of the cylinder a sub-wheel opened from", () => {
    // A sub-wheel straight above the root: under it is the root itself.
    const root = { center: { x: 640, y: 600 }, radius: 150 };
    const placed = placePlate({ x: 640, y: 323 }, 112.5, screen, [root]);
    expect(placed).toEqual({ x: 640 - PLATE_WIDTH / 2, y: 323 - 112.5 - 14 - PLATE_HEIGHT, above: true });
  });

  it("goes beside the cylinder when it's boxed in above and below", () => {
    const root = { center: { x: 640, y: 400 }, radius: 150 };
    // A sub-wheel at the top of the screen, opened upward from the root.
    const placed = placePlate({ x: 640, y: 130 }, 112.5, { width: 1280, height: 800 }, [root]);
    expect(placed).toEqual({ x: 640 + 112.5 + 14, y: 130 - PLATE_HEIGHT / 2, above: false });
  });

  it("keeps it on screen at the side edges", () => {
    expect(placePlate({ x: 20, y: 400 }, 150, screen).x).toBe(8);
    expect(placePlate({ x: 1910, y: 400 }, 150, screen).x).toBe(1920 - PLATE_WIDTH - 8);
  });

  it("stays on a screen too small for any side", () => {
    const placed = placePlate({ x: 200, y: 150 }, 150, { width: 400, height: 300 });
    expect(placed).toEqual({ x: 76, y: 300 - PLATE_HEIGHT - 8, above: false });
  });
});
