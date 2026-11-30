// Typed wrappers around Tauri commands and events.
//
// Outside Tauri (plain `npm run dev` in a browser) every call is served from
// fixture data, so the UI can be previewed and screenshotted without the app.
// This checks for the Tauri runtime, never for the OS.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ConfigView,
  GroupItem,
  InstalledApp,
  PlatformInfo,
  Settings,
  VaultError,
  VaultState,
  VaultStatus,
  WheelOpen,
} from "./types";
import {
  fixtureConfigPath,
  fixtureIcons,
  fixtureInstalledApps,
  fixturePlatformInfo,
  fixtureSettings,
  fixtureSiteIcons,
  fixtureTree,
  fixtureVault,
} from "./fixtures";
import { forOs } from "./items";

export const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * The browser preview's vault: any master password but "wrong" opens it.
 * Its passwords never leave this module, as the real ones never leave Rust.
 */
const preview = {
  vault: { ...fixtureVault.status, stored: [...fixtureVault.status.stored] },
  secrets: { ...fixtureVault.secrets } as Record<string, string>,
  listeners: [] as ((status: VaultStatus) => void)[],
};

function previewStatus(): VaultStatus {
  const unlocked = preview.vault.state === "unlocked";
  return { ...preview.vault, stored: unlocked ? Object.keys(preview.secrets) : [] };
}

/** Browser preview only: start with the vault in `state`. */
export function setPreviewVault(state: VaultState): void {
  preview.vault.state = state;
  preview.vault.problem =
    state === "unreadable" ? "vrrl can't read its vault file: its layout isn't one vrrl knows." : null;
  if (state === "missing") preview.secrets = {};
  const status = previewStatus();
  preview.listeners.forEach((listener) => listener(status));
}

const vaultError = (kind: VaultError["kind"], message: string): VaultError => ({ kind, message });

export async function getPlatformInfo(): Promise<PlatformInfo> {
  if (!inTauri) return fixturePlatformInfo;
  return invoke<PlatformInfo>("get_platform_info");
}

/** The wheel's item tree: only this system's items. The root is always a group. */
export async function getTree(): Promise<GroupItem> {
  if (!inTauri) return forOs(fixtureTree, fixturePlatformInfo.os);
  return invoke<GroupItem>("get_tree");
}

/** Run an item. Rust closes the wheel afterwards. */
export async function execute(id: string): Promise<void> {
  if (!inTauri) {
    console.info(`[preview] execute ${id}`);
    return;
  }
  await invoke("execute", { id });
}

/** The icon of the app or file at `path`, as a `data:` URL, or null. */
export async function appIcon(path: string): Promise<string | null> {
  if (!inTauri) return fixtureIcons[path] ?? null;
  return invoke<string | null>("app_icon", { path });
}

/**
 * The icon of the website at `origin` (`https://github.com`), as a `data:`
 * URL, or null: none, site icons are off, or no saved website is there.
 */
export async function siteIcon(origin: string): Promise<string | null> {
  if (!inTauri) return fixtureSiteIcons[origin] ?? null;
  return invoke<string | null>("site_icon", { address: origin });
}

/** The apps the system lists, for the app picker. Rejects with a message. */
export async function listInstalledApps(): Promise<InstalledApp[]> {
  if (!inTauri) return fixtureInstalledApps;
  return invoke<InstalledApp[]>("list_installed_apps");
}

/**
 * Ask for a file, or with `folder` a folder. Resolves with its path, or
 * null when the user cancels.
 */
export async function pickPath(options: { title: string; folder?: boolean }): Promise<string | null> {
  if (!inTauri) {
    console.info("[preview] pick path", options);
    return null;
  }
  const picked = await openDialog({ title: options.title, directory: options.folder ?? false, multiple: false });
  return typeof picked === "string" ? picked : null;
}

/** Hide the wheel. `restoreFocus` hands focus back to the app that had it. */
export async function hideWheel(restoreFocus: boolean): Promise<void> {
  if (!inTauri) return;
  await invoke("hide_wheel", { restoreFocus });
}

/** Close the wheel and open Settings, on the Vault tab with `vault`. */
export async function openSettings(vault = false): Promise<void> {
  if (!inTauri) {
    console.info("[preview] open settings", { vault });
    return;
  }
  await invoke("open_settings", { vault });
}

/**
 * Copy a password item's password; Rust closes the wheel. Rejects with a
 * `VaultError` of kind `locked` or `missing`, and the wheel stays open.
 */
export async function copySecret(id: string): Promise<void> {
  if (!inTauri) {
    if (preview.vault.state === "unlocked") {
      console.info(`[preview] copy the password of ${id}`);
      return;
    }
    throw preview.vault.state === "missing"
      ? vaultError("missing", "There's no vault yet. Set it up in Settings.")
      : vaultError("locked", "The vault is locked.");
  }
  await invoke("copy_secret", { id });
}

/** Copy a password item's user name; Rust closes the wheel. */
export async function copyUsername(id: string): Promise<void> {
  if (!inTauri) {
    console.info(`[preview] copy the user name of ${id}`);
    return;
  }
  await invoke("copy_username", { id });
}

export async function vaultStatus(): Promise<VaultStatus> {
  if (!inTauri) return previewStatus();
  return invoke<VaultStatus>("vault_status");
}

/** Unlock the vault. Rejects with a `VaultError` (`wrongPassword`, …). */
export async function vaultUnlock(password: string): Promise<void> {
  if (!inTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    if (password === "wrong") throw vaultError("wrongPassword", "Wrong master password. Try again.");
    setPreviewVault("unlocked");
    return;
  }
  await invoke("vault_unlock", { password });
}

/**
 * Create the vault, unlocked. With `replace`, the existing one is kept
 * aside first; resolves with where it went.
 */
export async function vaultCreate(password: string, replace: boolean): Promise<string | null> {
  if (!inTauri) {
    const kept = preview.vault.state === "missing" ? null : preview.vault.path.replace("vault.bin", "vault.old.bin");
    preview.secrets = {};
    setPreviewVault("unlocked");
    return replace ? kept : null;
  }
  return invoke<string | null>("vault_create", { password, replace });
}

export async function vaultChangePassword(current: string, next: string): Promise<void> {
  if (!inTauri) {
    if (current === "wrong") throw vaultError("wrongPassword", "Wrong master password. Try again.");
    return;
  }
  await invoke("vault_change_password", { current, new: next });
}

export async function vaultLock(): Promise<void> {
  if (!inTauri) {
    setPreviewVault("locked");
    return;
  }
  await invoke("vault_lock");
}

/** A stored password, for Settings to show. */
export async function vaultReveal(secretRef: string): Promise<string> {
  if (!inTauri) {
    const secret = preview.secrets[secretRef];
    if (secret === undefined) throw vaultError("notStored", "No password is stored for it. Enter one in Settings.");
    return secret;
  }
  return invoke<string>("vault_reveal", { secretRef });
}

/** Subscribe to the vault locking, unlocking, or changing what it stores. */
export async function onVaultStatus(handler: (status: VaultStatus) => void): Promise<() => void> {
  if (!inTauri) {
    preview.listeners.push(handler);
    return () => {
      preview.listeners = preview.listeners.filter((l) => l !== handler);
    };
  }
  return listen<VaultStatus>("vault://status", (e) => handler(e.payload));
}

/** The tab Settings was opened on (set by Rust before the page loads), if any. */
export function openingTab(): string | null {
  const tab = (window as { vrrlOpeningTab?: unknown }).vrrlOpeningTab;
  return typeof tab === "string" ? tab : null;
}

/** Subscribe to Rust asking the open Settings window to show a tab. */
export async function onShowTab(handler: (tab: string) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  return listen<string>("settings://show-tab", (e) => handler(e.payload));
}

/** Subscribe to the wheel opening. Returns an unsubscribe function. */
export async function onWheelOpen(
  handler: (event: WheelOpen) => void,
): Promise<() => void> {
  if (!inTauri) {
    // Browser preview: open once, as if the cursor were unknown.
    queueMicrotask(() => handler({ cursor: null, click: false }));
    return () => {};
  }
  // Rust emits this only to the wheel window.
  return listen<WheelOpen>("wheel://open", (e) => handler(e.payload));
}

/**
 * Subscribe to the wheel being hidden by Rust (focus lost, hotkey pressed
 * again). Returns an unsubscribe function.
 */
export async function onWheelClose(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  return listen("wheel://close", () => handler());
}

/** Subscribe to the mouse button held to open the wheel being let go. */
export async function onWheelRelease(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  return listen("wheel://release", () => handler());
}

/** Subscribe to the wheel's tree changing after Settings saved. */
export async function onTreeChanged(
  handler: (root: GroupItem) => void,
): Promise<() => void> {
  if (!inTauri) return () => {};
  return listen<GroupItem>("wheel://tree", (e) => handler(e.payload));
}

/** The config for Settings to edit. */
export async function getConfig(): Promise<ConfigView> {
  if (!inTauri) {
    return {
      settings: { ...fixtureSettings },
      root: structuredClone(fixtureTree),
      autostart: false,
      path: fixtureConfigPath,
      problem: null,
    };
  }
  return invoke<ConfigView>("get_config");
}

/**
 * Check, save and apply the config, and put `secrets` (passwords by their
 * `secretRef`) in the vault. Resolves with the config as saved; rejects
 * with a `SaveError`.
 */
export async function saveConfig(
  settings: Settings,
  root: GroupItem,
  autostart: boolean,
  secrets: Record<string, string>,
): Promise<ConfigView> {
  if (!inTauri) {
    console.info("[preview] save config", { settings, root, autostart, secrets: Object.keys(secrets) });
    if (Object.keys(secrets).length && preview.vault.state !== "unlocked") {
      throw { kind: "failed", message: "Unlock the vault to save the passwords you entered." };
    }
    Object.assign(preview.secrets, secrets);
    setPreviewVault(preview.vault.state);
    return { settings, root, autostart, path: fixtureConfigPath, problem: null };
  }
  return invoke<ConfigView>("save_config", { settings, root, autostart, secrets });
}

/**
 * Ask `shouldKeepOpen` whenever the user tries to close this window; when it
 * returns true, the window stays open. Returns an unsubscribe function.
 */
export async function onCloseRequested(
  shouldKeepOpen: () => boolean,
): Promise<() => void> {
  if (!inTauri) return () => {};
  return getCurrentWindow().onCloseRequested((event) => {
    if (shouldKeepOpen()) event.preventDefault();
  });
}

/** Close this window without asking `onCloseRequested` again. */
export async function closeWindow(): Promise<void> {
  if (!inTauri) {
    console.info("[preview] close window");
    return;
  }
  await getCurrentWindow().destroy();
}

/** Files dragged over or dropped on this window, positions in CSS pixels. */
export type FileDrag =
  | { type: "over"; x: number; y: number }
  | { type: "drop"; paths: string[]; x: number; y: number }
  | { type: "leave" };

/** Subscribe to files being dragged onto this window. */
export async function onFileDrag(handler: (event: FileDrag) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") {
      handler({ type: "leave" });
      return;
    }
    // Tauri reports physical pixels.
    const x = payload.position.x / window.devicePixelRatio;
    const y = payload.position.y / window.devicePixelRatio;
    if (payload.type === "drop") handler({ type: "drop", paths: payload.paths, x, y });
    else handler({ type: "over", x, y });
  });
}
