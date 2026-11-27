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
import type { ConfigView, GroupItem, InstalledApp, PlatformInfo, Settings, WheelOpen } from "./types";
import {
  fixtureConfigPath,
  fixtureIcons,
  fixtureInstalledApps,
  fixturePlatformInfo,
  fixtureTree,
} from "./fixtures";
import { forOs } from "./items";

export const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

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

/** Close the wheel and open Settings. */
export async function openSettings(): Promise<void> {
  if (!inTauri) {
    console.info("[preview] open settings");
    return;
  }
  await invoke("open_settings");
}

/** Subscribe to the wheel opening. Returns an unsubscribe function. */
export async function onWheelOpen(
  handler: (event: WheelOpen) => void,
): Promise<() => void> {
  if (!inTauri) {
    // Browser preview: open once, as if the cursor were unknown.
    queueMicrotask(() => handler({ cursor: null }));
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
      settings: { hotkey: null, restoreClipboard: true },
      root: structuredClone(fixtureTree),
      autostart: false,
      path: fixtureConfigPath,
      problem: null,
    };
  }
  return invoke<ConfigView>("get_config");
}

/**
 * Check, save and apply the config. Resolves with the config as saved;
 * rejects with a `SaveError` when nothing was saved.
 */
export async function saveConfig(
  settings: Settings,
  root: GroupItem,
  autostart: boolean,
): Promise<ConfigView> {
  if (!inTauri) {
    console.info("[preview] save config", { settings, root, autostart });
    return { settings, root, autostart, path: fixtureConfigPath, problem: null };
  }
  return invoke<ConfigView>("save_config", { settings, root, autostart });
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
