// App and website icons, fetched from Rust once per app path or site and
// kept while the page lives. Reading one in a template or `$derived`
// updates it when the icon arrives.

import { SvelteMap } from "svelte/reactivity";
import type { Item } from "./types";
import { appIcon, siteIcon } from "./api";
import { type IconSource, iconSourceFor } from "../wheel/icons";

const SITE = "site:";

const loaded = new SvelteMap<string, string | null>();
const asked = new Set<string>();

const keyOf = (source: IconSource) => (source.kind === "app" ? `app:${source.path}` : `${SITE}${source.origin}`);

function load(key: string, icon: Promise<string | null>): void {
  icon.then(
    (url) => loaded.set(key, url),
    () => loaded.set(key, null),
  );
}

function request(source: IconSource): string {
  const key = keyOf(source);
  if (!asked.has(key)) {
    asked.add(key);
    load(key, source.kind === "app" ? appIcon(source.path) : siteIcon(source.origin));
  }
  return key;
}

/** The item's own icon as an image URL, or null (none, or not loaded yet). */
export function iconImageFor(item: Item): string | null {
  const source = iconSourceFor(item);
  return source ? (loaded.get(request(source)) ?? null) : null;
}

/** The icon of the app or file at `path`, or null (none, or not loaded yet). */
export function iconImage(path: string): string | null {
  return loaded.get(request({ kind: "app", path })) ?? null;
}

/** Start fetching every icon in the tree, so the wheel opens with them. */
export function preloadIcons(item: Item): void {
  const source = iconSourceFor(item);
  if (source) request(source);
  if (item.type === "group") item.children.forEach(preloadIcons);
}

/**
 * After a save: site icons may have been turned on or off, and Rust answers
 * only for saved websites. Icons shown are asked for again and stay until
 * the answer arrives; sites without one are forgotten, so they're asked
 * again only if something still shows them (not a half-typed address).
 */
export function refreshSiteIcons(): void {
  for (const key of [...asked]) {
    if (!key.startsWith(SITE)) continue;
    if (loaded.get(key)) {
      load(key, siteIcon(key.slice(SITE.length)));
    } else {
      asked.delete(key);
      loaded.delete(key);
    }
  }
}
