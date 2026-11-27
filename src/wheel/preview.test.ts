import { describe, expect, it } from "vitest";
import { readPreviewScript } from "./preview";

describe("readPreviewScript", () => {
  it("reads the open position, moves, keys and background", () => {
    expect(readPreviewScript("?at=400,300&moves=400,200;420,120&keys=ArrowRight,Enter&bg=%23fff")).toEqual({
      at: { x: 400, y: 300 },
      moves: [
        { x: 400, y: 200 },
        { x: 420, y: 120 },
      ],
      keys: ["ArrowRight", "Enter"],
      background: "#fff",
      vault: null,
    });
  });

  it("returns an empty script for no parameters", () => {
    expect(readPreviewScript("")).toEqual({ at: null, moves: [], keys: [], background: null, vault: null });
  });

  it("reads the pretend vault's state, ignoring unknown ones", () => {
    expect(readPreviewScript("?vault=missing").vault).toBe("missing");
    expect(readPreviewScript("?vault=open").vault).toBeNull();
  });

  it("skips malformed points", () => {
    expect(readPreviewScript("?at=abc&moves=1,2;x,3;4").moves).toEqual([{ x: 1, y: 2 }]);
    expect(readPreviewScript("?at=abc").at).toBeNull();
  });
});
