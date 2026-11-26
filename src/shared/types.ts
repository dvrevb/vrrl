// Shapes shared with Rust. Field names match the serde (camelCase) output
// of `src-tauri/src/platform/mod.rs`.

export type Os = "windows" | "macos" | "linux";
export type Session = "x11" | "wayland";

/** How the wheel's hotkey is bound on this platform. */
export type HotkeyMode =
  /** vrrl registers the shortcut itself (Windows, macOS, X11). */
  | "native"
  /** The desktop's GlobalShortcuts portal owns the binding (Wayland). */
  | "portal"
  /** No global shortcut API: the user binds `vrrl --open` in their desktop. */
  | "external";

export interface Features {
  /** The cursor position is known when the wheel opens. */
  cursorPosition: boolean;
  /** Focus goes back to the previous app when the wheel closes. */
  focusRestore: boolean;
  /** Holding a mouse button can open the wheel. */
  mouseHold: boolean;
  /** Snippets can be pasted into the previous app (otherwise copy only). */
  paste: boolean;
}

export interface ModifierLabels {
  ctrl: string;
  alt: string;
  shift: string;
  meta: string;
}

export interface PlatformInfo {
  os: Os;
  session: Session | null;
  hotkeyMode: HotkeyMode;
  /** The bound shortcut, when known. */
  hotkey: string | null;
  features: Features;
  modifierLabels: ModifierLabels;
  pasteKey: string;
  appPickerLabel: string;
}

export interface Point {
  x: number;
  y: number;
}

/** Payload of the `wheel://open` event. */
export interface WheelOpen {
  /** Cursor in CSS pixels relative to the wheel window, or null when unknown. */
  cursor: Point | null;
}
