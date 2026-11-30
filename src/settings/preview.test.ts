import { describe, expect, it } from "vitest";
import { asTab, readSettingsPreview } from "./preview";

describe("readSettingsPreview", () => {
  it("defaults to the Wheel tab with nothing set up", () => {
    expect(readSettingsPreview("")).toEqual({
      tab: "wheel",
      vault: null,
      select: null,
      add: null,
      rename: null,
      attempt: false,
      problem: false,
      mode: null,
      pick: null,
      master: null,
      mouse: null,
    });
  });

  it("reads every parameter", () => {
    expect(
      readSettingsPreview(
        "?tab=general&vault=missing&select=websites/github&add=password&rename=Git%20hub&attempt=1&problem=1&mode=portal&pick=st&master=summer%202019&mouse=middle",
      ),
    ).toEqual({
      tab: "general",
      vault: "missing",
      select: "websites/github",
      add: "password",
      rename: "Git hub",
      attempt: true,
      problem: true,
      mode: "portal",
      pick: "st",
      master: "summer 2019",
      mouse: "middle",
    });
  });

  it("opens the Vault tab", () => {
    expect(readSettingsPreview("?tab=vault").tab).toBe("vault");
  });

  it("opens the app picker with an empty search", () => {
    expect(readSettingsPreview("?pick=").pick).toBe("");
  });

  it("ignores values it doesn't know", () => {
    expect(readSettingsPreview("?tab=passwords&add=rocket&mode=magic&vault=open&mouse=left")).toMatchObject({
      tab: "wheel",
      vault: null,
      add: null,
      mode: null,
      mouse: null,
    });
  });
});

describe("asTab", () => {
  it("accepts Settings' tabs only", () => {
    expect(asTab("vault")).toBe("vault");
    expect(asTab("general")).toBe("general");
    expect(asTab("passwords")).toBeNull();
    expect(asTab(null)).toBeNull();
  });
});
