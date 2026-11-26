import type { PlatformInfo } from "./types";

/** Used by `api.ts` when the page runs outside Tauri (browser preview). */
export const fixturePlatformInfo: PlatformInfo = {
  os: "windows",
  session: null,
  hotkeyMode: "native",
  hotkey: "Ctrl+Alt+Space",
  features: {
    cursorPosition: true,
    focusRestore: true,
    mouseHold: true,
    paste: true,
  },
  modifierLabels: { ctrl: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win" },
  pasteKey: "Ctrl+V",
  appPickerLabel: "Start menu apps",
};
