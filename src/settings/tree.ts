// Edits to the item tree. These mutate the tree in place (Settings edits a
// `$state` draft) and are pure otherwise, so they're tested without a DOM.

import type { GroupItem, Item, ItemType, Os, PlatformInfo, Shell } from "../shared/types";
import { OS_ORDER } from "./labels";

/** The item types Settings can add: all of them. */
export type AddableType = ItemType;

export interface Located {
  item: Item;
  /** The group holding the item; null for the root. */
  parent: GroupItem | null;
  /** The item's position in its parent. */
  index: number;
  /** The groups from the root down to the item's parent. */
  ancestors: GroupItem[];
}

export function isGroup(item: Item): item is GroupItem {
  return item.type === "group";
}

export function locate(root: GroupItem, id: string): Located | null {
  if (root.id === id) return { item: root, parent: null, index: 0, ancestors: [] };
  const search = (group: GroupItem, ancestors: GroupItem[]): Located | null => {
    const path = [...ancestors, group];
    for (const [index, child] of group.children.entries()) {
      if (child.id === id) return { item: child, parent: group, index, ancestors: path };
      if (isGroup(child)) {
        const found = search(child, path);
        if (found) return found;
      }
    }
    return null;
  };
  return search(root, []);
}

/** Every group in the tree, parents before children. */
export function groups(root: GroupItem): GroupItem[] {
  const all: GroupItem[] = [];
  const visit = (group: GroupItem) => {
    all.push(group);
    group.children.filter(isGroup).forEach(visit);
  };
  visit(root);
  return all;
}

/** How many items a group holds, at every depth. */
export function countItems(group: GroupItem): number {
  return group.children.reduce((n, child) => n + 1 + (isGroup(child) ? countItems(child) : 0), 0);
}

export function removeItem(root: GroupItem, id: string): Item | null {
  const found = locate(root, id);
  if (!found?.parent) return null;
  found.parent.children.splice(found.index, 1);
  return found.item;
}

/** Put `item` into group `parentId` at `index` (clamped to the group's length). */
export function insertItem(root: GroupItem, parentId: string, index: number, item: Item): boolean {
  const parent = locate(root, parentId)?.item;
  if (!parent || !isGroup(parent)) return false;
  parent.children.splice(Math.max(0, Math.min(index, parent.children.length)), 0, item);
  return true;
}

/** Whether item `id` may move into group `parentId`: never into itself or its own contents. */
export function canMoveInto(root: GroupItem, id: string, parentId: string): boolean {
  const target = locate(root, parentId);
  if (!target || !isGroup(target.item) || id === root.id) return false;
  return target.item.id !== id && !target.ancestors.some((g) => g.id === id);
}

/**
 * Move item `id` into group `parentId` so it lands before what is now at
 * `index` there (an index counted before the move, the way a drop line sits
 * between two rows).
 */
export function moveItem(root: GroupItem, id: string, parentId: string, index: number): boolean {
  const from = locate(root, id);
  if (!from?.parent || !canMoveInto(root, id, parentId)) return false;
  const target = from.parent.id === parentId && from.index < index ? index - 1 : index;
  from.parent.children.splice(from.index, 1);
  return insertItem(root, parentId, target, from.item);
}

/** Swap an item with its neighbour above (-1) or below (+1). */
export function shift(root: GroupItem, id: string, delta: -1 | 1): boolean {
  const found = locate(root, id);
  if (!found?.parent) return false;
  const siblings = found.parent.children;
  const to = found.index + delta;
  if (to < 0 || to >= siblings.length) return false;
  [siblings[found.index], siblings[to]] = [siblings[to]!, siblings[found.index]!];
  return true;
}

/** A fresh id that no item in `root` uses. */
export function newId(root: GroupItem, random: () => number = Math.random): string {
  for (;;) {
    const id = `item-${Math.floor(random() * 0x100000000).toString(16).padStart(8, "0")}`;
    if (!locate(root, id)) return id;
  }
}

/**
 * A fresh ref for a password item's password in the vault. Random, so a
 * config copied to another machine never points at an unrelated password.
 */
export function newSecretRef(
  fill: (bytes: Uint8Array<ArrayBuffer>) => void = (b) => crypto.getRandomValues(b),
): string {
  const bytes = new Uint8Array(8);
  fill(bytes);
  return `secret-${Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("")}`;
}

/** Every password ref in the tree, on every system. */
export function secretRefs(root: GroupItem): Set<string> {
  const refs = new Set<string>();
  const visit = (item: Item) => {
    if (item.type === "password") refs.add(item.secretRef);
    else if (isGroup(item)) item.children.forEach(visit);
  };
  visit(root);
  return refs;
}

/** A new, empty item of `type`, ready for its form. */
export function newItem(type: AddableType, id: string, info: PlatformInfo): Item {
  switch (type) {
    case "password":
      return { type, id, label: "", secretRef: newSecretRef() };
    case "group":
      return { type, id, label: "", children: [] };
    case "website":
      return { type, id, label: "", url: "" };
    case "app":
      return { type, id, label: "", path: "" };
    case "path":
      return { type, id, label: "", path: "" };
    case "script":
      return { type, id, label: "", shell: info.shells[0] ?? "sh", command: "", showWindow: false };
    case "snippet":
      return { type, id, label: "", text: "", mode: info.features.paste ? "paste" : "copy" };
    case "system":
      return { type, id, label: "", action: info.systemActions[0] ?? "lock" };
  }
}

const APP_EXTENSIONS = new Set(["exe", "lnk", "app", "desktop", "appimage"]);
const SCRIPT_SHELLS: Record<string, Shell[]> = {
  ps1: ["powershell", "pwsh"],
  bat: ["cmd"],
  cmd: ["cmd"],
  sh: ["bash", "sh", "zsh"],
};

/** The last part of a path, without trailing separators. */
export function baseName(path: string): string {
  return path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? path;
}

/** A name for an app or script picked by its file: the file's name without its extension. */
export function labelFromPath(path: string): string {
  const name = baseName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/**
 * The item a dropped file becomes: an app for programs and shortcuts, a
 * script for script files this system can run, a file or folder otherwise.
 */
export function itemFromPath(path: string, id: string, shells: Shell[]): Item {
  const name = baseName(path);
  const dot = name.lastIndexOf(".");
  const ext = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
  const stem = dot > 0 ? name.slice(0, dot) : name;
  if (APP_EXTENSIONS.has(ext)) return { type: "app", id, label: stem, path };
  const shell = SCRIPT_SHELLS[ext]?.find((s) => shells.includes(s));
  if (shell) return { type: "script", id, label: stem, shell, file: path, showWindow: false };
  return { type: "path", id, label: name, path };
}

/** `github.com` becomes `https://github.com`; anything with a scheme stays as it is. */
export function normalizeUrl(input: string): string {
  const url = input.trim();
  if (/^[a-z][a-z0-9+.-]*:/i.test(url)) return url;
  if (/^[^\s/]+\.[^\s/]+(\/\S*)?$/.test(url)) return `https://${url}`;
  return url;
}

/** A name for a website from its address: its host without `www.`. */
export function labelFromUrl(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

/**
 * JSON with object keys sorted, so two drafts compare equal however their
 * fields came to be set.
 */
export function stableJson(value: unknown): string {
  return JSON.stringify(value, (_key, v: unknown) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : v,
  );
}

/** A group's place in the tree, as people read it: `System › Power`. */
export function groupPath(root: GroupItem, id: string): string {
  if (id === root.id) return "The wheel";
  const found = locate(root, id);
  if (!found) return "";
  const name = (item: Item) => item.label.trim() || "New group";
  return [...found.ancestors.slice(1).map(name), name(found.item)].join(" › ");
}

/** Set which systems an item shows on. All of them is stored as none. */
export function setPlatforms(item: Item, platforms: Os[]): void {
  const list = OS_ORDER.filter((os) => platforms.includes(os));
  if (list.length === OS_ORDER.length || list.length === 0) delete item.platforms;
  else item.platforms = list;
}

const trimmed = (value: string | undefined) => {
  const v = value?.trim();
  return v ? v : undefined;
};

/**
 * A copy of the tree as it should be saved: names and paths trimmed, empty
 * optional fields left out.
 */
export function normalizeTree<T extends Item>(item: T): T {
  const copy = { ...item, label: item.label.trim() } as Item;
  if (!copy.icon) delete copy.icon;
  if (!copy.platforms?.length) delete copy.platforms;
  switch (copy.type) {
    case "group":
      copy.children = copy.children.map(normalizeTree);
      break;
    case "website":
      copy.url = copy.url.trim();
      setOptional(copy, "browser", trimmed(copy.browser));
      break;
    case "app": {
      copy.path = copy.path.trim();
      const args = (copy.args ?? []).map((a) => a.trim()).filter(Boolean);
      setOptional(copy, "args", args.length ? args : undefined);
      setOptional(copy, "cwd", trimmed(copy.cwd));
      break;
    }
    case "path":
      copy.path = copy.path.trim();
      break;
    case "script":
      if (copy.command !== undefined) copy.command = copy.command.trim();
      if (copy.file !== undefined) copy.file = copy.file.trim();
      break;
    case "password":
      setOptional(copy, "username", trimmed(copy.username));
      break;
    default:
      break;
  }
  return copy as T;
}

function setOptional<T extends object, K extends keyof T>(target: T, key: K, value: T[K] | undefined) {
  if (value === undefined) delete target[key];
  else target[key] = value;
}
