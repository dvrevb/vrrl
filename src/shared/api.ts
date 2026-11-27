// Typed wrappers around Tauri commands and events.
//
// Outside Tauri (plain `npm run dev` in a browser) every call is served from
// fixture data, so the UI can be previewed and screenshotted without the app.
// This checks for the Tauri runtime, never for the OS.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { GroupItem, PlatformInfo, WheelOpen } from "./types";
import { fixturePlatformInfo, fixtureTree } from "./fixtures";

export const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function getPlatformInfo(): Promise<PlatformInfo> {
  if (!inTauri) return fixturePlatformInfo;
  return invoke<PlatformInfo>("get_platform_info");
}

/** The wheel's item tree. The root is always a group. */
export async function getTree(): Promise<GroupItem> {
  if (!inTauri) return fixtureTree;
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
