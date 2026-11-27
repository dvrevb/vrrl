// What stops the config from being saved, checked as the user types. Rust
// checks the same rules again on save (`validate` in core/config.rs).

import type { GroupItem, Item, ModifierLabels, PlatformInfo, Problem, Settings } from "../shared/types";
import { showsOn } from "../shared/items";
import { OS_NAMES } from "./labels";

const MODIFIERS = new Set([
  "ctrl",
  "control",
  "alt",
  "option",
  "super",
  "meta",
  "cmd",
  "command",
  "commandorcontrol",
  "cmdorctrl",
]);

/**
 * Why `accelerator` can't be the wheel's shortcut, or null if it can. One
 * without Ctrl, Alt or the system key would take over a key people type
 * with (Shift doesn't count: Shift+K is a capital K).
 */
export function hotkeyProblem(accelerator: string, labels: ModifierLabels): string | null {
  const parts = accelerator.split("+").map((p) => p.trim());
  const key = parts.pop() ?? "";
  if (!key) return "The shortcut needs a key besides the modifiers.";
  if (parts.some((m) => MODIFIERS.has(m.toLowerCase()))) return null;
  return `Add ${labels.ctrl}, ${labels.alt} or ${labels.meta}, so the shortcut doesn't take over a key you type with.`;
}

/** `https://…`, `mailto:…`, `vscode://…`: a scheme, then something after it. */
function hasScheme(url: string): boolean {
  const match = /^[a-z][a-z0-9+.-]*:(.*)$/i.exec(url);
  return !!match && match[1]!.replace(/^\/+/, "") !== "";
}

const blank = (value: string | undefined) => !value?.trim();

export function validateConfig(settings: Settings, root: GroupItem, info: PlatformInfo): Problem[] {
  const problems: Problem[] = [];
  if (settings.hotkey !== null) {
    const message = hotkeyProblem(settings.hotkey, info.modifierLabels);
    if (message) problems.push({ itemId: null, field: "hotkey", message });
  }
  const check = (item: Item, isRoot: boolean) => {
    // Items for other systems are checked there.
    if (!showsOn(item, info.os)) return;
    const problem = (field: string, message: string) =>
      problems.push({ itemId: item.id, field, message });
    if (!isRoot && blank(item.label)) problem("label", "Give this item a name.");
    const os = OS_NAMES[info.os];
    switch (item.type) {
      case "group":
        item.children.forEach((child) => check(child, false));
        break;
      case "website":
        if (!hasScheme(item.url.trim())) problem("url", "Enter a web address, like https://example.com.");
        break;
      case "app":
        if (blank(item.path)) problem("path", "Enter the app's path, or drop the app onto this window.");
        break;
      case "path":
        if (blank(item.path)) problem("path", "Enter the path of a file or folder.");
        break;
      case "script": {
        if (!info.shells.includes(item.shell)) {
          problem(
            "shell",
            `${item.shell} doesn't run on ${os}. Pick another shell, or don't show this item on ${os}.`,
          );
        }
        const command = !blank(item.command);
        const file = !blank(item.file);
        if (command && file) problem("command", "Run either a command or a script file, not both.");
        else if (!command && !file) {
          if (item.file !== undefined) problem("file", "Enter the path of the script file.");
          else problem("command", "Enter the command to run.");
        }
        break;
      }
      case "snippet":
        if (item.text === "") problem("text", "Enter the snippet's text.");
        break;
      case "system":
        if (!info.systemActions.includes(item.action)) {
          problem(
            "action",
            `This action isn't available here. Pick another one, or don't show this item on ${os}.`,
          );
        }
        break;
      case "password":
        if (blank(item.secretRef)) problem("secretRef", "This password isn't linked to the vault.");
        break;
    }
  };
  check(root, true);
  return problems;
}
