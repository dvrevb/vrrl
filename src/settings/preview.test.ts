import { describe, expect, it } from "vitest";
import { readSettingsPreview } from "./preview";

describe("readSettingsPreview", () => {
  it("defaults to the Wheel tab with nothing set up", () => {
    expect(readSettingsPreview("")).toEqual({
      tab: "wheel",
      select: null,
      add: null,
      rename: null,
      attempt: false,
      problem: false,
      mode: null,
      pick: null,
    });
  });

  it("reads every parameter", () => {
    expect(
      readSettingsPreview(
        "?tab=general&select=websites/github&add=script&rename=Git%20hub&attempt=1&problem=1&mode=portal&pick=st",
      ),
    ).toEqual({
      tab: "general",
      select: "websites/github",
      add: "script",
      rename: "Git hub",
      attempt: true,
      problem: true,
      mode: "portal",
      pick: "st",
    });
  });

  it("opens the app picker with an empty search", () => {
    expect(readSettingsPreview("?pick=").pick).toBe("");
  });

  it("ignores values it doesn't know", () => {
    expect(readSettingsPreview("?tab=vault&add=password&mode=magic")).toMatchObject({
      tab: "wheel",
      add: null,
      mode: null,
    });
  });
});
