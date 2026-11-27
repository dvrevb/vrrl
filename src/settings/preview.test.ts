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
    });
  });

  it("reads every parameter", () => {
    expect(
      readSettingsPreview("?tab=general&select=websites/github&add=script&rename=Git%20hub&attempt=1&problem=1&mode=portal"),
    ).toEqual({
      tab: "general",
      select: "websites/github",
      add: "script",
      rename: "Git hub",
      attempt: true,
      problem: true,
      mode: "portal",
    });
  });

  it("ignores values it doesn't know", () => {
    expect(readSettingsPreview("?tab=vault&add=password&mode=magic")).toMatchObject({
      tab: "wheel",
      add: null,
      mode: null,
    });
  });
});
