// Shapes shared with Rust. Field names match the serde (camelCase) output
// of `src-tauri/src/platform/mod.rs`, `src-tauri/src/core/model.rs`,
// `src-tauri/src/core/config.rs`, `src-tauri/src/core/vault.rs` and
// `src-tauri/src/commands.rs`. `InstalledApp` mirrors `platform::InstalledApp`.

export type Os = "windows" | "macos" | "linux";

interface ItemBase {
  id: string;
  label: string;
  /** A built-in glyph name (see `src/wheel/icons.ts`). */
  icon?: string;
  /** The systems this item appears on. Missing or empty means all. */
  platforms?: Os[];
}

export type Shell = "powershell" | "pwsh" | "cmd" | "sh" | "bash" | "zsh";

export type SystemAction =
  | "lock"
  | "sleep"
  | "restart"
  | "shutdown"
  | "playPause"
  | "nextTrack"
  | "previousTrack"
  | "mute"
  | "volumeUp"
  | "volumeDown"
  | "screenshot"
  | "showDesktop"
  | "taskManager"
  | "emptyTrash"
  | "toggleDarkMode";

export interface GroupItem extends ItemBase {
  type: "group";
  children: Item[];
}

export type Item =
  | GroupItem
  | (ItemBase & { type: "website"; url: string; browser?: string })
  | (ItemBase & { type: "app"; path: string; args?: string[]; cwd?: string })
  | (ItemBase & { type: "path"; path: string })
  | (ItemBase & {
      type: "script";
      shell: Shell;
      command?: string;
      file?: string;
      showWindow: boolean;
    })
  | (ItemBase & { type: "snippet"; text: string; mode: "paste" | "copy" })
  | (ItemBase & { type: "system"; action: SystemAction })
  | (ItemBase & { type: "password"; username?: string; secretRef: string });

export type ItemType = Item["type"];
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
  /** What goes between the keys of a shortcut: "+", or "" on macOS. */
  joiner: string;
}

export interface PlatformInfo {
  os: Os;
  session: Session | null;
  hotkeyMode: HotkeyMode;
  /** The bound shortcut, when known. */
  hotkey: string | null;
  /** The shortcut used when the user hasn't picked one. */
  defaultHotkey: string;
  features: Features;
  modifierLabels: ModifierLabels;
  pasteKey: string;
  appPickerLabel: string;
  /** Shells a script can run in here, the default first. */
  shells: Shell[];
  /** System actions this platform can run. */
  systemActions: SystemAction[];
}

/** A mouse button that opens the wheel when held. Back and Forward are the side buttons. */
export type MouseButton = "middle" | "back" | "forward";

/** The settings stored in config.json. */
export interface Settings {
  /** The wheel's shortcut (`Ctrl+Alt+Space`), or null for the platform default. */
  hotkey: string | null;
  /** After pasting a snippet, put back the text the clipboard held before. */
  restoreClipboard: boolean;
  /** How long a copied password stays on the clipboard (5–600). */
  clipboardClearSeconds: number;
  /** How long the vault stays unlocked without being used (1–1440). */
  vaultLockMinutes: number;
  /** The mouse button that opens the wheel when held, or null for none. */
  mouseButton: MouseButton | null;
  /** How long the mouse button is held before the wheel opens (150–1500). */
  holdMilliseconds: number;
  /** Leave the mouse button to the app while a full-screen app is in front. */
  pauseInFullscreen: boolean;
  /** Show each website's own icon, fetched from the site. */
  siteIcons: boolean;
  /** Play the wheel's clicks: cylinders locking in and turning, an item chosen. */
  clickSound: boolean;
}

export type VaultState = "missing" | "locked" | "unlocked" | "unreadable";

/** Where the vault stands (`vault_status`, `vault://status`). Mirrors `core::vault::Status`. */
export interface VaultStatus {
  state: VaultState;
  /** The password refs that have a password, while unlocked. */
  stored: string[];
  /** Why vault.bin can't be used, when it can't. */
  problem: string | null;
  /** Where vault.bin lives. */
  path: string;
}

/** Why a vault command failed. Mirrors `core::vault::VaultError`. */
export interface VaultError {
  kind: "missing" | "locked" | "wrongPassword" | "notStored" | "exists" | "unreadable" | "failed";
  /** Ready to show. */
  message: string;
}

/** An app Settings' app picker offers (`list_installed_apps`). */
export interface InstalledApp {
  name: string;
  /** What an app item's `path` is set to. */
  path: string;
}

/** What Settings edits, as returned by `get_config` and `save_config`. */
export interface ConfigView {
  settings: Settings;
  /** The whole tree, including items meant for other systems. */
  root: GroupItem;
  /** Whether vrrl starts when the user signs in. */
  autostart: boolean;
  /** Where config.json lives. */
  path: string;
  /** Why config.json couldn't be read at startup, if it couldn't. */
  problem: string | null;
}

/** Something to fix before the config can be saved. */
export interface Problem {
  /** The item at fault, or null for a setting or the tree as a whole. */
  itemId: string | null;
  /** The field at fault, named as in the JSON (`label`, `url`, `hotkey`, …). */
  field: string;
  message: string;
}

/** Why `save_config` didn't save. Nothing was saved in either case. */
export type SaveError =
  | { kind: "invalid"; problems: Problem[] }
  | { kind: "failed"; message: string };

export interface Point {
  x: number;
  y: number;
}

/** Payload of the `wheel://open` event. */
export interface WheelOpen {
  /** Cursor in CSS pixels relative to the wheel window, or null when unknown. */
  cursor: Point | null;
  /** Play the wheel's clicks (Settings' Sound). */
  click: boolean;
}
