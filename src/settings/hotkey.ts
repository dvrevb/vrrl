// Recording and showing the wheel's shortcut.
//
// Shortcuts are stored in Tauri's accelerator syntax: modifiers, then a key
// named by its W3C `KeyboardEvent.code` (letters and digits shortened, `K`
// for `KeyK`). Naming the physical key keeps a shortcut on the same keys
// whatever the keyboard layout. Rust's global-shortcut plugin parses every
// key named here (see `native_hotkey.rs`'s tests).

import type { ModifierLabels } from "../shared/types";

export interface KeyPress {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

const NAMED_KEYS = new Set([
  "Space",
  "Enter",
  "Tab",
  "Backspace",
  "Delete",
  "Insert",
  "Home",
  "End",
  "PageUp",
  "PageDown",
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "Backquote",
  "Minus",
  "Equal",
  "BracketLeft",
  "BracketRight",
  "Backslash",
  "Semicolon",
  "Quote",
  "Comma",
  "Period",
  "Slash",
]);

function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad[0-9]$/.test(code)) return code;
  return NAMED_KEYS.has(code) ? code : null;
}

/** Whether a key press is only a modifier going down, so recording should wait for more. */
export function isModifierOnly(press: KeyPress): boolean {
  return MODIFIER_CODES.has(press.code);
}

/**
 * The accelerator a key press makes, or null for a key that can't be part
 * of a shortcut (a lone modifier, a media key, an unidentified key).
 */
export function acceleratorFor(press: KeyPress): string | null {
  if (isModifierOnly(press)) return null;
  const key = keyName(press.code);
  if (!key) return null;
  const modifiers = [
    press.ctrlKey && "Ctrl",
    press.altKey && "Alt",
    press.shiftKey && "Shift",
    press.metaKey && "Super",
  ].filter((m): m is string => !!m);
  return [...modifiers, key].join("+");
}

const KEY_LABELS: Record<string, string> = {
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  PageUp: "Page Up",
  PageDown: "Page Down",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

const MODIFIER_ORDER = ["ctrl", "alt", "shift", "meta"] as const;
type Modifier = (typeof MODIFIER_ORDER)[number];

const MODIFIER_NAMES: Record<string, Modifier> = {
  ctrl: "ctrl",
  control: "ctrl",
  commandorcontrol: "ctrl",
  cmdorctrl: "ctrl",
  alt: "alt",
  option: "alt",
  shift: "shift",
  super: "meta",
  meta: "meta",
  cmd: "meta",
  command: "meta",
};

/** An accelerator as this system writes shortcuts: `Ctrl+Alt+Space`, `⇧⌘Space`. */
export function formatAccelerator(accelerator: string, labels: ModifierLabels): string {
  const parts = accelerator.split("+").map((p) => p.trim());
  const key = parts.pop() ?? "";
  const held = new Set(parts.map((p) => MODIFIER_NAMES[p.toLowerCase()]).filter(Boolean));
  const numpad = /^Numpad([0-9])$/.exec(key);
  const keyLabel = numpad ? `Num ${numpad[1]}` : (KEY_LABELS[key] ?? key);
  return [...MODIFIER_ORDER.filter((m) => held.has(m)).map((m) => labels[m]), keyLabel].join(
    labels.joiner,
  );
}
