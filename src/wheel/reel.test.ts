import { describe, expect, it } from "vitest";
import { REEL_MS, REEL_TURNS, reelProgress, reelTicks } from "./reel";

describe("reelProgress", () => {
  it("starts at the flick and ends where the bolt catches it", () => {
    expect(reelProgress(0)).toBe(0);
    expect(reelProgress(1)).toBeCloseTo(1, 10);
  });

  it("stays put before the flick and after the catch", () => {
    expect(reelProgress(-0.5)).toBe(0);
    expect(reelProgress(1.5)).toBeCloseTo(1, 10);
  });

  it("slows down but is still turning when it's caught", () => {
    const speed = (u: number) => (reelProgress(u + 0.001) - reelProgress(u)) / 0.001;
    expect(speed(0)).toBeGreaterThan(speed(0.5));
    expect(speed(0.5)).toBeGreaterThan(speed(0.998));
    expect(speed(0.998)).toBeGreaterThan(0);
  });
});

describe("reelTicks", () => {
  it("ticks once per chamber on every turn, the last as it's caught", () => {
    const ticks = reelTicks(6);
    expect(ticks).toHaveLength(6 * REEL_TURNS);
    expect(ticks.at(-1)).toBeCloseTo(REEL_MS, 6);
  });

  it("ticks where the spin passes each chamber", () => {
    const ticks = reelTicks(8);
    ticks.forEach((ms, i) => expect(reelProgress(ms / REEL_MS)).toBeCloseTo((i + 1) / ticks.length, 9));
  });

  it("ticks further apart as the cylinder slows", () => {
    const ticks = reelTicks(6);
    const gaps = ticks.slice(1).map((ms, i) => ms - ticks[i]!);
    gaps.slice(1).forEach((gap, i) => expect(gap).toBeGreaterThan(gaps[i]!));
  });
});
