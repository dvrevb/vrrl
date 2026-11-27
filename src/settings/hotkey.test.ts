import { describe, expect, it } from "vitest";
import type { ModifierLabels } from "../shared/types";
import { acceleratorFor, formatAccelerator, isModifierOnly, type KeyPress } from "./hotkey";

const press = (code: string, mods: Partial<KeyPress> = {}): KeyPress => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

const windows: ModifierLabels = { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win", joiner: "+" };
const mac: ModifierLabels = { ctrl: "⌃", alt: "⌥", shift: "⇧", meta: "⌘", joiner: "" };

describe("acceleratorFor", () => {
  it("names modifiers in a fixed order, then the key", () => {
    expect(acceleratorFor(press("Space", { altKey: true, ctrlKey: true }))).toBe("Ctrl+Alt+Space");
    expect(acceleratorFor(press("KeyK", { metaKey: true, shiftKey: true }))).toBe("Shift+Super+K");
  });

  it("shortens letters and digits and keeps other key names", () => {
    expect(acceleratorFor(press("Digit1", { ctrlKey: true }))).toBe("Ctrl+1");
    expect(acceleratorFor(press("F12", { altKey: true }))).toBe("Alt+F12");
    expect(acceleratorFor(press("Numpad5", { ctrlKey: true }))).toBe("Ctrl+Numpad5");
    expect(acceleratorFor(press("BracketLeft", { ctrlKey: true }))).toBe("Ctrl+BracketLeft");
  });

  it("waits while only modifiers are down", () => {
    expect(isModifierOnly(press("ControlLeft", { ctrlKey: true }))).toBe(true);
    expect(acceleratorFor(press("ControlLeft", { ctrlKey: true }))).toBeNull();
    expect(acceleratorFor(press("MetaRight", { metaKey: true }))).toBeNull();
  });

  it("ignores keys that can't be part of a shortcut", () => {
    expect(acceleratorFor(press("MediaPlayPause"))).toBeNull();
    expect(acceleratorFor(press(""))).toBeNull();
    expect(acceleratorFor(press("F25", { ctrlKey: true }))).toBeNull();
  });
});

describe("formatAccelerator", () => {
  it("writes shortcuts the way the system does", () => {
    expect(formatAccelerator("Ctrl+Alt+Space", windows)).toBe("Ctrl+Alt+Space");
    expect(formatAccelerator("Super+Shift+Space", mac)).toBe("⇧⌘Space");
  });

  it("puts modifiers in the usual order whatever the stored order", () => {
    expect(formatAccelerator("Super+Alt+Ctrl+K", windows)).toBe("Ctrl+Alt+Win+K");
  });

  it("understands other modifier spellings", () => {
    expect(formatAccelerator("Control+Option+Command+K", mac)).toBe("⌃⌥⌘K");
  });

  it("shows punctuation and arrows as people read them", () => {
    expect(formatAccelerator("Ctrl+Alt+Backquote", windows)).toBe("Ctrl+Alt+`");
    expect(formatAccelerator("Ctrl+ArrowUp", windows)).toBe("Ctrl+Up");
    expect(formatAccelerator("Ctrl+Numpad5", windows)).toBe("Ctrl+Num 5");
  });
});
