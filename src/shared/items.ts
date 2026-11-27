// Item helpers shared by the wheel and Settings. Mirrors `Item::shows_on`
// and `Item::for_os` in `src-tauri/src/core/model.rs`.

import type { GroupItem, Item, Os } from "./types";

/** Whether `item` appears on `os`. No platforms listed means every system. */
export function showsOn(item: Item, os: Os): boolean {
  return !item.platforms?.length || item.platforms.includes(os);
}

/** A copy of `group` without the items meant for other systems. */
export function forOs(group: GroupItem, os: Os): GroupItem {
  return {
    ...group,
    children: group.children
      .filter((child) => showsOn(child, os))
      .map((child) => (child.type === "group" ? forOs(child, os) : child)),
  };
}
