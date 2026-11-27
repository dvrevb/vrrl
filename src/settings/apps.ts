// Searching the app picker's list.

import type { InstalledApp } from "../shared/types";

/**
 * The apps whose names hold every word of `query`, ignoring case. Names
 * that start with the query come first; otherwise the list keeps its order.
 */
export function filterApps(apps: InstalledApp[], query: string): InstalledApp[] {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return apps;
  const start = words.join(" ");
  const matches = apps.filter((app) => {
    const name = app.name.toLocaleLowerCase();
    return words.every((word) => name.includes(word));
  });
  const first = matches.filter((app) => app.name.toLocaleLowerCase().startsWith(start));
  return [...first, ...matches.filter((app) => !first.includes(app))];
}
