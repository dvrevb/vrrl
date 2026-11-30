// Browser preview of Settings (`npm run dev`, outside Tauri): URL parameters
// set up a state to look at or screenshot, e.g.
// `/settings.html?select=websites/github&rename=Git%20hub`.
//
// - `tab=vault|general`: open that tab
// - `vault=missing|locked|unlocked|unreadable`: the pretend vault's state
//   (locked by default; any master password but "wrong" unlocks it)
// - `select=<id>`: select an item
// - `add=<type>`: add a new item of that type to the selection
// - `rename=<text>`: rename the selected item (leaves unsaved changes)
// - `attempt=1`: try to save, showing every problem
// - `problem=1`: pretend config.json couldn't be read
// - `mode=portal|external`: pretend the desktop binds the shortcut
// - `pick=<search>`: open the app picker for the selected app item, with
//   that search typed (`pick=` for none)
// - `master=<text>`: type that into the Vault tab's new-master-password
//   field, to see its strength rating (with `tab=vault&vault=missing`)
// - `mouse=middle|back|forward`: choose that mouse button for the wheel
//   (with `tab=general`; leaves unsaved changes)

import type { HotkeyMode, MouseButton, VaultState } from "../shared/types";
import type { AddableType } from "./tree";

export type Tab = "wheel" | "vault" | "general";

/** A tab's name as Rust or a URL gives it, if it's one of Settings' tabs. */
export function asTab(name: string | null): Tab | null {
  return name === "wheel" || name === "vault" || name === "general" ? name : null;
}

export interface SettingsPreview {
  tab: Tab;
  vault: VaultState | null;
  select: string | null;
  add: AddableType | null;
  rename: string | null;
  attempt: boolean;
  problem: boolean;
  mode: HotkeyMode | null;
  /** The app picker's search, or null to leave the picker closed. */
  pick: string | null;
  /** Typed into the new-master-password field, or null to leave it empty. */
  master: string | null;
  /** The mouse button chosen for the wheel, or null to leave the setting. */
  mouse: MouseButton | null;
}

const ADDABLE = new Set(["group", "website", "app", "path", "script", "snippet", "system", "password"]);
const MODES = new Set(["native", "portal", "external"]);
const VAULT_STATES = new Set(["missing", "locked", "unlocked", "unreadable"]);
const MOUSE_BUTTONS = new Set(["middle", "back", "forward"]);

export function readSettingsPreview(search: string): SettingsPreview {
  const params = new URLSearchParams(search);
  const add = params.get("add");
  const mode = params.get("mode");
  const vault = params.get("vault");
  const mouse = params.get("mouse");
  return {
    tab: asTab(params.get("tab")) ?? "wheel",
    vault: vault && VAULT_STATES.has(vault) ? (vault as VaultState) : null,
    select: params.get("select"),
    add: add && ADDABLE.has(add) ? (add as AddableType) : null,
    rename: params.get("rename"),
    attempt: params.get("attempt") === "1",
    problem: params.get("problem") === "1",
    mode: mode && MODES.has(mode) ? (mode as HotkeyMode) : null,
    pick: params.get("pick"),
    master: params.get("master"),
    mouse: mouse && MOUSE_BUTTONS.has(mouse) ? (mouse as MouseButton) : null,
  };
}
