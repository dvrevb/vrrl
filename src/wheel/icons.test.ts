import { describe, expect, it } from "vitest";
import type { Item } from "../shared/types";
import { GLYPHS, glyphFor, iconSourceFor, initialOf, siteOf } from "./icons";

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

describe("iconSourceFor", () => {
  it("shows an app's own icon", () => {
    expect(iconSourceFor({ type: "app", id: "a", label: "Code", path: " code.exe " })).toEqual({
      kind: "app",
      path: "code.exe",
    });
  });

  it("shows a website's site icon", () => {
    const item: Item = { type: "website", id: "w", label: "Issues", url: "https://github.com/dvrevb/vrrl/issues" };
    expect(iconSourceFor(item)).toEqual({ kind: "site", origin: "https://github.com" });
  });

  it("lets a picked glyph win", () => {
    const site: Item = { type: "website", id: "w", label: "GitHub", url: "https://github.com", icon: "globe" };
    const app: Item = { type: "app", id: "a", label: "Code", path: "code.exe", icon: "terminal" };
    expect(iconSourceFor(site)).toBeNull();
    expect(iconSourceFor(app)).toBeNull();
  });

  it("has none for addresses that aren't websites, empty paths and other kinds", () => {
    expect(iconSourceFor({ type: "website", id: "w", label: "Mail", url: "mailto:me@example.com" })).toBeNull();
    expect(iconSourceFor({ type: "app", id: "a", label: "New app", path: "  " })).toBeNull();
    expect(iconSourceFor({ type: "path", id: "p", label: "Home", path: "~" })).toBeNull();
  });
});

describe("siteOf", () => {
  it("keeps the scheme, host and a port other than the default", () => {
    expect(siteOf(" https://GitHub.com/a?b=1#c ")).toBe("https://github.com");
    expect(siteOf("http://localhost:8080/app")).toBe("http://localhost:8080");
    expect(siteOf("https://example.com:443/")).toBe("https://example.com");
  });

  it("has no site for other schemes or text that isn't an address", () => {
    expect(siteOf("ms-settings:display")).toBeNull();
    expect(siteOf("file:///C:/Users")).toBeNull();
    expect(siteOf("github.com")).toBeNull();
    expect(siteOf("https://")).toBeNull();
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
