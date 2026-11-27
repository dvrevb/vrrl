import { describe, expect, it } from "vitest";
import type { Item } from "../shared/types";
import { GLYPHS, glyphFor, initialOf } from "./icons";

describe("glyphFor", () => {
  it("uses the item's named glyph", () => {
    const item: Item = { type: "app", id: "t", label: "Terminal", path: "wt.exe", icon: "terminal" };
    expect(glyphFor(item)).toBe(GLYPHS.terminal);
  });

  it("picks a glyph by system action", () => {
    expect(glyphFor({ type: "system", id: "s", label: "Sleep", action: "sleep" })).toBe(GLYPHS.moon);
  });

  it("falls back to the kind's glyph when the named icon doesn't exist", () => {
    const item: Item = { type: "path", id: "p", label: "Projects", path: "~/p", icon: "nope" };
    expect(glyphFor(item)).toBe(GLYPHS.folder);
  });

  it("has no glyph for websites and apps without an icon", () => {
    expect(glyphFor({ type: "website", id: "w", label: "GitHub", url: "https://github.com" })).toBeNull();
    expect(glyphFor({ type: "app", id: "a", label: "Code", path: "code.exe" })).toBeNull();
  });
});

describe("initialOf", () => {
  it("takes the first letter or digit, upper-cased", () => {
    expect(initialOf("github")).toBe("G");
    expect(initialOf("  (beta) app")).toBe("B");
    expect(initialOf("7-Zip")).toBe("7");
  });

  it("handles letters outside ASCII", () => {
    expect(initialOf("çalışma")).toBe("Ç");
  });

  it("shows a question mark when there's nothing to show", () => {
    expect(initialOf("¯\\_(ツ)_/¯".replace("ツ", ""))).toBe("?");
  });
});
