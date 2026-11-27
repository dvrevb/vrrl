// App icons, fetched from Rust once per path and kept while the page lives.
// Reading one in a template or `$derived` updates it when the icon arrives.

import { SvelteMap } from "svelte/reactivity";
import type { Item } from "./types";
import { appIcon } from "./api";
import { iconSourceFor } from "../wheel/icons";

const loaded = new SvelteMap<string, string | null>();
const asked = new Set<string>();

function request(path: string): void {
  if (asked.has(path)) return;
  asked.add(path);
  appIcon(path).then(
    (url) => loaded.set(path, url),
    () => loaded.set(path, null),
  );
}

/** The item's own icon as an image URL, or null (none, or not loaded yet). */
export function iconImageFor(item: Item): string | null {
  const path = iconSourceFor(item);
  return path ? iconImage(path) : null;
}

/** The icon of the app or file at `path`, or null (none, or not loaded yet). */
export function iconImage(path: string): string | null {
  request(path);
  return loaded.get(path) ?? null;
}

/** Start fetching every icon in the tree, so the wheel opens with them. */
export function preloadIcons(item: Item): void {
  const path = iconSourceFor(item);
  if (path) request(path);
  if (item.type === "group") item.children.forEach(preloadIcons);
}
