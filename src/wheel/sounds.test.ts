import { describe, expect, it } from "vitest";
import { listen } from "./sounds";

const level = (key: number, spinSeq = 0) => ({ key, spinSeq });

describe("listen", () => {
  it("locks the root in as the wheel opens", () => {
    const { sounds, heard } = listen(new Map(), [level(0)]);
    expect(sounds).toEqual(["lock"]);
    expect([...heard]).toEqual([[0, 0]]);
  });

  it("locks a sub-wheel in, more softly, as it opens", () => {
    const { sounds } = listen(new Map([[0, 0]]), [level(0), level(1)]);
    expect(sounds).toEqual(["subLock"]);
  });

  it("ticks once as a cylinder turns", () => {
    const { sounds, heard } = listen(new Map([[0, 0], [1, 2]]), [level(0), level(1, 3)]);
    expect(sounds).toEqual(["tick"]);
    expect(heard.get(1)).toBe(3);
  });

  it("stays quiet when nothing opened or turned", () => {
    expect(listen(new Map([[0, 0], [1, 0]]), [level(0), level(1)]).sounds).toEqual([]);
  });

  it("stays quiet as a sub-wheel closes, and forgets it", () => {
    const { sounds, heard } = listen(new Map([[0, 0], [1, 0]]), [level(0)]);
    expect(sounds).toEqual([]);
    expect(heard.has(1)).toBe(false);
  });

  it("locks a sub-wheel in again when it's opened again", () => {
    // Closing the group's wheel and opening it again gives it a new key.
    const { sounds } = listen(new Map([[0, 0]]), [level(0), level(2)]);
    expect(sounds).toEqual(["subLock"]);
  });

  it("forgets everything as the wheel closes", () => {
    const { sounds, heard } = listen(new Map([[0, 1], [1, 0]]), []);
    expect(sounds).toEqual([]);
    expect(heard.size).toBe(0);
  });
});
