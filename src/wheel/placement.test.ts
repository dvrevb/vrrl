import { describe, expect, it } from "vitest";
import { POINTER_WAIT_MS, resolvePlacement } from "./placement";

const viewport = { width: 1920, height: 1080 };

describe("resolvePlacement", () => {
  it("uses the cursor from Rust when it's known", () => {
    expect(
      resolvePlacement({
        cursor: { x: 10, y: 20 },
        pointer: { x: 500, y: 500 },
        elapsedMs: 0,
        viewport,
      }),
    ).toEqual({ point: { x: 10, y: 20 }, source: "cursor" });
  });

  it("falls back to the first pointer event when the cursor is unknown", () => {
    expect(
      resolvePlacement({
        cursor: null,
        pointer: { x: 300, y: 400 },
        elapsedMs: 5,
        viewport,
      }),
    ).toEqual({ point: { x: 300, y: 400 }, source: "pointer" });
  });

  it("keeps waiting for a pointer event inside the wait window", () => {
    expect(
      resolvePlacement({
        cursor: null,
        pointer: null,
        elapsedMs: POINTER_WAIT_MS - 1,
        viewport,
      }),
    ).toBeNull();
  });

  it("uses the viewport center once the wait is over", () => {
    expect(
      resolvePlacement({
        cursor: null,
        pointer: null,
        elapsedMs: POINTER_WAIT_MS,
        viewport,
      }),
    ).toEqual({ point: { x: 960, y: 540 }, source: "center" });
  });
});
