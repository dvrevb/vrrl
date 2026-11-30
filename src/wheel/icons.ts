// Built-in glyphs: stroked paths on a 24×24 grid, plus optional filled
// paths. An item's `icon` is only ever used as a key into this table.

import type { Item, SystemAction } from "../shared/types";

export interface Glyph {
  stroke: string[];
  fill?: string[];
}

const circle = (cx: number, cy: number, r: number) =>
  `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;

const speaker = "M4 9.5h3.5L12 6v12l-4.5-3.5H4z";

export const GLYPHS: Record<string, Glyph> = {
  activity: { stroke: ["M3 12h4l2.5-6 4 12 2.5-6H21"] },
  apps: { stroke: ["M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"] },
  clipboard: {
    stroke: [
      "M9 4h6v3H9z",
      "M15 5h2.5a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1H9",
      "M9 12h6M9 16h4",
    ],
  },
  contrast: { stroke: [circle(12, 12, 8.5)], fill: ["M12 3.5a8.5 8.5 0 0 1 0 17z"] },
  desktop: { stroke: ["M3 5h18v11H3z", "M9 20h6M12 16v4"] },
  document: { stroke: ["M6 3h8l4 4v14H6z", "M14 3v4h4", "M9 12h6M9 16h6"] },
  download: { stroke: ["M12 4v11M7.5 10.5 12 15l4.5-4.5", "M5 20h14"] },
  folder: { stroke: ["M3 7a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"] },
  gear: {
    stroke: [
      circle(12, 12, 3),
      circle(12, 12, 6.5),
      "M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3",
      "M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1",
    ],
  },
  globe: {
    stroke: [
      circle(12, 12, 9),
      "M12 3c-3 3.2-3 14.8 0 18M12 3c3 3.2 3 14.8 0 18",
      "M3 12h18M4.6 7.5h14.8M4.6 16.5h14.8",
    ],
  },
  home: { stroke: ["M4 11l8-7 8 7", "M6 9.5V20h12V9.5", "M10 20v-5h4v5"] },
  key: { stroke: [circle(8, 15, 4), "M10.9 12.1 20 3", "M16 7l2.5 2.5M18.5 4.5 21 7"] },
  lock: { stroke: ["M6 11h12v9H6z", "M8.5 11V8a3.5 3.5 0 0 1 7 0v3"] },
  moon: { stroke: ["M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"] },
  music: { stroke: ["M9 18V6l10-2v12", circle(7, 18, 2), circle(17, 16, 2)] },
  mute: { stroke: [speaker, "M16 9.5l5 5M21 9.5l-5 5"] },
  next: { stroke: ["M6 6l8 6-8 6z", "M18 6v12"] },
  playPause: { stroke: ["M4 6l7 6-7 6z", "M15 6v12M19 6v12"] },
  power: { stroke: ["M12 3v9", "M6.3 6.8a8 8 0 1 0 11.4 0"] },
  previous: { stroke: ["M18 6l-8 6 8 6z", "M6 6v12"] },
  restart: { stroke: ["M20 12a8 8 0 1 1-2.3-5.6", "M20 4v4.5h-4.5"] },
  screenshot: {
    stroke: [
      "M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3",
      circle(12, 12, 2.5),
    ],
  },
  sliders: {
    stroke: ["M4 7h9M17 7h3M4 17h3M11 17h9", circle(15, 7, 2), circle(9, 17, 2)],
  },
  terminal: { stroke: ["M4 5h16v14H4z", "M7.5 9.5 10.5 12l-3 2.5M12.5 15h4"] },
  trash: { stroke: ["M4 7h16M9 7V4h6v3", "M6 7l1 13h10l1-13", "M10 11v5M14 11v5"] },
  volumeDown: { stroke: [speaker, "M15.5 9a4 4 0 0 1 0 6"] },
  volumeUp: { stroke: [speaker, "M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"] },
};

const SYSTEM_GLYPHS: Record<SystemAction, string> = {
  lock: "lock",
  sleep: "moon",
  restart: "restart",
  shutdown: "power",
  playPause: "playPause",
  nextTrack: "next",
  previousTrack: "previous",
  mute: "mute",
  volumeUp: "volumeUp",
  volumeDown: "volumeDown",
  screenshot: "screenshot",
  showDesktop: "desktop",
  taskManager: "activity",
  emptyTrash: "trash",
  toggleDarkMode: "contrast",
};

/**
 * The glyph to draw for an item: its own icon if that names a built-in
 * glyph, else one picked by kind. Null means "show the label's first letter".
 */
export function glyphFor(item: Item): Glyph | null {
  const named = item.icon ? GLYPHS[item.icon] : undefined;
  if (named) return named;
  switch (item.type) {
    case "system":
      return GLYPHS[SYSTEM_GLYPHS[item.action]] ?? null;
    case "path":
      return GLYPHS.folder ?? null;
    case "script":
      return GLYPHS.terminal ?? null;
    case "snippet":
      return GLYPHS.clipboard ?? null;
    case "password":
      return GLYPHS.key ?? null;
    default:
      return null;
  }
}

/** Where an item's own icon comes from: an app's file, or a website's site. */
export type IconSource = { kind: "app"; path: string } | { kind: "site"; origin: string };

/**
 * Where the own icon an item shows comes from: an app's or a website's,
 * unless a glyph was picked for it. Null for everything else.
 */
export function iconSourceFor(item: Item): IconSource | null {
  if (item.icon && GLYPHS[item.icon]) return null;
  if (item.type === "app") {
    const path = item.path.trim();
    return path === "" ? null : { kind: "app", path };
  }
  if (item.type === "website") {
    const origin = siteOf(item.url);
    return origin === null ? null : { kind: "site", origin };
  }
  return null;
}

/**
 * The site a web address belongs to, as its origin (`https://github.com`),
 * for http and https addresses. Null for anything else (`mailto:`).
 */
export function siteOf(url: string): string | null {
  let parsed: URL;
  try {
    parsed = new URL(url.trim());
  } catch {
    return null;
  }
  if ((parsed.protocol !== "http:" && parsed.protocol !== "https:") || parsed.hostname === "") return null;
  return parsed.origin;
}

/** The first letter or digit of a label, for items without a glyph. */
export function initialOf(label: string): string {
  const match = label.match(/[\p{L}\p{N}]/u);
  return match ? match[0].toLocaleUpperCase() : "?";
}
