import { describe, expect, it } from "vitest";
import type { GroupItem, Item } from "./types";
import { forOs, showsOn } from "./items";

const leaf = (id: string, platforms?: Item["platforms"]): Item => ({ type: "path", id, label: id, path: "~", platforms });

describe("showsOn", () => {
  it("shows an item without platforms everywhere", () => {
    expect(showsOn(leaf("a"), "linux")).toBe(true);
    expect(showsOn(leaf("a", []), "macos")).toBe(true);
  });

  it("shows an item with platforms only there", () => {
    expect(showsOn(leaf("a", ["macos"]), "windows")).toBe(false);
    expect(showsOn(leaf("a", ["macos", "windows"]), "windows")).toBe(true);
  });
});

describe("forOs", () => {
  it("drops other systems' items and groups with their contents", () => {
    const root: GroupItem = {
      type: "group",
      id: "root",
      label: "vrrl",
      children: [
        leaf("all"),
        leaf("mac", ["macos"]),
        { type: "group", id: "g", label: "g", children: [leaf("win", ["windows"]), leaf("linux", ["linux"])] },
        { type: "group", id: "lg", label: "lg", platforms: ["linux"], children: [leaf("in-lg")] },
      ],
    };
    const windows = forOs(root, "windows");
    expect(windows.children.map((c) => c.id)).toEqual(["all", "g"]);
    expect((windows.children[1] as GroupItem).children.map((c) => c.id)).toEqual(["win"]);
    expect(root.children).toHaveLength(4);
  });
});
