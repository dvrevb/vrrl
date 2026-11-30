import { describe, expect, it } from "vitest";
import type { GroupItem, Item, Settings } from "../shared/types";
import { fixturePlatformInfo as info, fixtureSettings as settings } from "../shared/fixtures";
import { hotkeyProblem, validateConfig } from "./validate";

const root = (children: Item[]): GroupItem => ({ type: "group", id: "root", label: "vrrl", children });
const found = (children: Item[], s: Settings = settings) =>
  validateConfig(s, root(children), info).map((p) => [p.itemId, p.field]);

describe("validateConfig", () => {
  it("accepts a complete config", () => {
    expect(
      found([
        { type: "website", id: "w", label: "Docs", url: "https://example.com" },
        { type: "website", id: "m", label: "Mail", url: "mailto:me@example.com" },
        { type: "script", id: "s", label: "Date", shell: "pwsh", command: "Get-Date", showWindow: false },
        { type: "system", id: "x", label: "Mute", action: "mute" },
        { type: "group", id: "g", label: "Empty", children: [] },
      ]),
    ).toEqual([]);
  });

  it("needs a name on every item but the root", () => {
    expect(found([{ type: "path", id: "p", label: "  ", path: "~" }])).toEqual([["p", "label"]]);
  });

  it("needs a web address with a scheme", () => {
    expect(
      found([
        { type: "website", id: "bare", label: "B", url: "example.com" },
        { type: "website", id: "empty", label: "E", url: "" },
        { type: "website", id: "scheme", label: "S", url: "https://" },
      ]),
    ).toEqual([
      ["bare", "url"],
      ["empty", "url"],
      ["scheme", "url"],
    ]);
  });

  it("needs a path for apps and files", () => {
    expect(
      found([
        { type: "app", id: "a", label: "A", path: " " },
        { type: "path", id: "p", label: "P", path: "" },
      ]),
    ).toEqual([
      ["a", "path"],
      ["p", "path"],
    ]);
  });

  it("needs a script to run a command or a file, not both", () => {
    expect(
      found([
        { type: "script", id: "neither", label: "N", shell: "cmd", command: "", showWindow: false },
        { type: "script", id: "nofile", label: "F", shell: "cmd", file: "", showWindow: false },
        { type: "script", id: "both", label: "B", shell: "cmd", command: "dir", file: "a.cmd", showWindow: false },
      ]),
    ).toEqual([
      ["neither", "command"],
      ["nofile", "file"],
      ["both", "command"],
    ]);
  });

  it("needs a shell this system has", () => {
    const problems = validateConfig(
      settings,
      root([{ type: "script", id: "z", label: "Z", shell: "zsh", command: "ls", showWindow: false }]),
      info,
    );
    expect(problems).toEqual([
      {
        itemId: "z",
        field: "shell",
        message: "zsh doesn't run on Windows. Pick another shell, or don't show this item on Windows.",
      },
    ]);
  });

  it("needs a system action this system can run", () => {
    const limited = { ...info, systemActions: ["mute" as const] };
    const problems = validateConfig(
      settings,
      root([{ type: "system", id: "d", label: "Desktop", action: "showDesktop" }]),
      limited,
    );
    expect(problems.map((p) => p.field)).toEqual(["action"]);
  });

  it("needs a snippet's text", () => {
    expect(found([{ type: "snippet", id: "t", label: "T", text: "", mode: "paste" }])).toEqual([["t", "text"]]);
  });

  it("skips items meant for other systems, with their contents", () => {
    expect(
      found([
        { type: "script", id: "z", label: "Z", shell: "zsh", command: "ls", showWindow: false, platforms: ["macos"] },
        {
          type: "group",
          id: "g",
          label: "Mac",
          platforms: ["macos", "linux"],
          children: [{ type: "website", id: "w", label: "", url: "" }],
        },
      ]),
    ).toEqual([]);
  });

  it("checks the shortcut setting", () => {
    expect(found([], { ...settings, hotkey: "Shift+K" })).toEqual([[null, "hotkey"]]);
    expect(found([], { ...settings, hotkey: "Ctrl+Alt+K" })).toEqual([]);
  });

  it("keeps the vault's timers in range, as whole numbers", () => {
    expect(found([], { ...settings, clipboardClearSeconds: 4, vaultLockMinutes: 0 })).toEqual([
      [null, "clipboardClearSeconds"],
      [null, "vaultLockMinutes"],
    ]);
    expect(found([], { ...settings, clipboardClearSeconds: 600, vaultLockMinutes: 1440 })).toEqual([]);
    expect(found([], { ...settings, clipboardClearSeconds: 601, vaultLockMinutes: 1441 })).toHaveLength(2);
    // An emptied number field.
    const emptied = { ...settings, clipboardClearSeconds: null as unknown as number, vaultLockMinutes: 2.5 };
    expect(found([], emptied)).toHaveLength(2);
  });

  it("keeps the hold time in range while a mouse button is chosen", () => {
    const middle = { ...settings, mouseButton: "middle" as const };
    expect(found([], { ...middle, holdMilliseconds: 149 })).toEqual([[null, "holdMilliseconds"]]);
    expect(found([], { ...middle, holdMilliseconds: 150 })).toEqual([]);
    expect(found([], { ...middle, holdMilliseconds: 1500 })).toEqual([]);
    expect(found([], { ...middle, holdMilliseconds: 1501 })).toEqual([[null, "holdMilliseconds"]]);
    // An emptied number field.
    expect(found([], { ...middle, holdMilliseconds: null as unknown as number })).toHaveLength(1);
  });

  it("doesn't check the hold time without a mouse button", () => {
    expect(found([], { ...settings, mouseButton: null, holdMilliseconds: 0 })).toEqual([]);
  });

  it("needs a password once the vault can tell which are stored", () => {
    const items: Item[] = [
      { type: "password", id: "bank", label: "Bank", secretRef: "r1" },
      { type: "password", id: "router", label: "Router", secretRef: "r2" },
    ];
    // Locked: nothing to go by.
    expect(found(items)).toEqual([]);
    const problems = validateConfig(settings, root(items), info, new Set(["r1"]));
    expect(problems).toEqual([{ itemId: "router", field: "secret", message: "Enter the password." }]);
  });
});

describe("hotkeyProblem", () => {
  const labels = info.modifierLabels;

  it("accepts a shortcut with Ctrl, Alt or the system key", () => {
    expect(hotkeyProblem("Ctrl+Alt+Space", labels)).toBeNull();
    expect(hotkeyProblem("Super+Shift+K", labels)).toBeNull();
    expect(hotkeyProblem("Alt+F5", labels)).toBeNull();
  });

  it("rejects a shortcut that would take over a typed key", () => {
    expect(hotkeyProblem("Shift+K", labels)).toBe(
      "Add Ctrl, Alt or Win, so the shortcut doesn't take over a key you type with.",
    );
    expect(hotkeyProblem("K", labels)).not.toBeNull();
  });

  it("rejects modifiers without a key", () => {
    expect(hotkeyProblem("Ctrl+", labels)).toBe("The shortcut needs a key besides the modifiers.");
  });
});
