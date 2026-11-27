import { describe, expect, it } from "vitest";
import type { GroupItem, Item } from "../shared/types";
import { fixturePlatformInfo } from "../shared/fixtures";
import {
  baseName,
  canMoveInto,
  countItems,
  groupPath,
  groups,
  insertItem,
  itemFromPath,
  labelFromPath,
  labelFromUrl,
  locate,
  moveItem,
  newId,
  newItem,
  newSecretRef,
  normalizeTree,
  normalizeUrl,
  removeItem,
  secretRefs,
  setPlatforms,
  shift,
  stableJson,
} from "./tree";

const leaf = (id: string): Item => ({ type: "path", id, label: id, path: "~" });
const group = (id: string, children: Item[]): GroupItem => ({ type: "group", id, label: id, children });

/** root: a, g(b, h(c)), d */
function tree(): GroupItem {
  return group("root", [leaf("a"), group("g", [leaf("b"), group("h", [leaf("c")])]), leaf("d")]);
}

const ids = (g: GroupItem) => g.children.map((c) => c.id);
const child = (root: GroupItem, id: string) => locate(root, id)!.item as GroupItem;

describe("locate", () => {
  it("finds a nested item with its parent, position and ancestors", () => {
    const found = locate(tree(), "c")!;
    expect(found.item.id).toBe("c");
    expect(found.parent?.id).toBe("h");
    expect(found.index).toBe(0);
    expect(found.ancestors.map((g) => g.id)).toEqual(["root", "g", "h"]);
  });

  it("finds the root without a parent", () => {
    expect(locate(tree(), "root")).toMatchObject({ parent: null, ancestors: [] });
  });

  it("returns null for a missing id", () => {
    expect(locate(tree(), "nope")).toBeNull();
  });
});

describe("tree summaries", () => {
  it("lists groups parents first", () => {
    expect(groups(tree()).map((g) => g.id)).toEqual(["root", "g", "h"]);
  });

  it("counts items at every depth", () => {
    expect(countItems(tree())).toBe(6);
    expect(countItems(group("empty", []))).toBe(0);
  });
});

describe("removeItem and insertItem", () => {
  it("removes an item and returns it", () => {
    const root = tree();
    expect(removeItem(root, "b")?.id).toBe("b");
    expect(ids(child(root, "g"))).toEqual(["h"]);
  });

  it("never removes the root", () => {
    const root = tree();
    expect(removeItem(root, "root")).toBeNull();
  });

  it("inserts at a position, clamped to the group", () => {
    const root = tree();
    insertItem(root, "g", 1, leaf("x"));
    insertItem(root, "g", 99, leaf("y"));
    expect(ids(child(root, "g"))).toEqual(["b", "x", "h", "y"]);
  });

  it("won't insert into something that isn't a group", () => {
    expect(insertItem(tree(), "a", 0, leaf("x"))).toBe(false);
  });
});

describe("moveItem", () => {
  it("moves down within a group, counting positions before the move", () => {
    const root = tree();
    // Drop line under "d": before position 3.
    expect(moveItem(root, "a", "root", 3)).toBe(true);
    expect(ids(root)).toEqual(["g", "d", "a"]);
  });

  it("moves up within a group", () => {
    const root = tree();
    moveItem(root, "d", "root", 0);
    expect(ids(root)).toEqual(["d", "a", "g"]);
  });

  it("moves into another group", () => {
    const root = tree();
    moveItem(root, "a", "h", 1);
    expect(ids(root)).toEqual(["g", "d"]);
    expect(ids(child(root, "h"))).toEqual(["c", "a"]);
  });

  it("moves a group out with its contents", () => {
    const root = tree();
    moveItem(root, "h", "root", 0);
    expect(ids(root)).toEqual(["h", "a", "g", "d"]);
    expect(ids(child(root, "h"))).toEqual(["c"]);
  });

  it("refuses to move a group into itself or its own contents", () => {
    const root = tree();
    expect(canMoveInto(root, "g", "g")).toBe(false);
    expect(canMoveInto(root, "g", "h")).toBe(false);
    expect(moveItem(root, "g", "h", 0)).toBe(false);
    expect(ids(root)).toEqual(["a", "g", "d"]);
  });

  it("refuses to move the root or into a non-group", () => {
    const root = tree();
    expect(canMoveInto(root, "root", "g")).toBe(false);
    expect(canMoveInto(root, "b", "a")).toBe(false);
  });
});

describe("shift", () => {
  it("swaps an item with its neighbour", () => {
    const root = tree();
    expect(shift(root, "g", 1)).toBe(true);
    expect(ids(root)).toEqual(["a", "d", "g"]);
    expect(shift(root, "g", -1)).toBe(true);
    expect(ids(root)).toEqual(["a", "g", "d"]);
  });

  it("stops at either end", () => {
    const root = tree();
    expect(shift(root, "a", -1)).toBe(false);
    expect(shift(root, "d", 1)).toBe(false);
    expect(ids(root)).toEqual(["a", "g", "d"]);
  });
});

describe("newId", () => {
  it("makes an id no item uses, trying again on a clash", () => {
    const root = group("root", [leaf("item-00000001")]);
    const draws = [1 / 0x100000000, 2 / 0x100000000];
    expect(newId(root, () => draws.shift()!)).toBe("item-00000002");
  });
});

describe("newItem", () => {
  it("starts a script in this system's default shell", () => {
    expect(newItem("script", "s", fixturePlatformInfo)).toMatchObject({ shell: "powershell", command: "" });
  });

  it("copies snippets where pasting isn't possible", () => {
    const info = { ...fixturePlatformInfo, features: { ...fixturePlatformInfo.features, paste: false } };
    expect(newItem("snippet", "s", info)).toMatchObject({ mode: "copy" });
  });

  it("starts a system action with one this system supports", () => {
    const info = { ...fixturePlatformInfo, systemActions: ["mute" as const] };
    expect(newItem("system", "s", info)).toMatchObject({ action: "mute" });
  });

  it("links a new password to a ref of its own", () => {
    const a = newItem("password", "a", fixturePlatformInfo);
    const b = newItem("password", "b", fixturePlatformInfo);
    expect(a).toMatchObject({ type: "password", label: "" });
    expect(a.type === "password" && b.type === "password" && a.secretRef !== b.secretRef).toBe(true);
  });
});

describe("newSecretRef", () => {
  it("is 64 random bits in hex", () => {
    expect(newSecretRef((bytes) => bytes.fill(0xab))).toBe("secret-abababababababab");
    expect(newSecretRef()).toMatch(/^secret-[0-9a-f]{16}$/);
  });
});

describe("secretRefs", () => {
  it("collects password refs at every depth and for every system", () => {
    const root = group("root", [
      { type: "password", id: "p1", label: "Bank", secretRef: "r1" },
      group("g", [{ type: "password", id: "p2", label: "Mac", secretRef: "r2", platforms: ["macos"] }, leaf("x")]),
    ]);
    expect(secretRefs(root)).toEqual(new Set(["r1", "r2"]));
  });
});

describe("labelFromPath", () => {
  it("names an item after the file, without its extension", () => {
    expect(labelFromPath("C:\\Program Files\\GIMP 2\\bin\\gimp-2.10.exe")).toBe("gimp-2.10");
    expect(labelFromPath("/Applications/Safari.app/")).toBe("Safari");
    expect(labelFromPath("/usr/bin/htop")).toBe("htop");
    expect(labelFromPath("/home/ada/.profile")).toBe(".profile");
  });
});

describe("itemFromPath", () => {
  const shells = fixturePlatformInfo.shells;

  it("turns programs and shortcuts into apps named after the file", () => {
    expect(itemFromPath("C:\\Tools\\Code.exe", "i", shells)).toEqual({
      type: "app",
      id: "i",
      label: "Code",
      path: "C:\\Tools\\Code.exe",
    });
    expect(itemFromPath("/Applications/Visual Studio Code.app/", "i", shells)).toMatchObject({
      type: "app",
      label: "Visual Studio Code",
    });
    expect(itemFromPath("C:\\Desk\\Mail.LNK", "i", shells)).toMatchObject({ type: "app", label: "Mail" });
  });

  it("turns script files into scripts for a shell this system has", () => {
    expect(itemFromPath("C:\\backup.ps1", "i", shells)).toMatchObject({
      type: "script",
      label: "backup",
      shell: "powershell",
      file: "C:\\backup.ps1",
    });
    expect(itemFromPath("C:\\build.cmd", "i", shells)).toMatchObject({ type: "script", shell: "cmd" });
  });

  it("keeps a script this system can't run as a file", () => {
    expect(itemFromPath("C:\\deploy.sh", "i", shells)).toMatchObject({ type: "path", label: "deploy.sh" });
  });

  it("turns anything else into a file or folder with its full name", () => {
    expect(itemFromPath("D:\\Notes\\plan.pdf", "i", shells)).toMatchObject({ type: "path", label: "plan.pdf" });
    expect(itemFromPath("/home/ada/Projects/", "i", shells)).toMatchObject({ type: "path", label: "Projects" });
    expect(itemFromPath("/home/ada/.config", "i", shells)).toMatchObject({ type: "path", label: ".config" });
  });

  it("reads the last part of either kind of path", () => {
    expect(baseName("C:\\a\\b.txt")).toBe("b.txt");
    expect(baseName("/a/b/")).toBe("b");
  });
});

describe("normalizeUrl", () => {
  it("adds https to a bare domain", () => {
    expect(normalizeUrl(" github.com ")).toBe("https://github.com");
    expect(normalizeUrl("example.com/docs?q=1")).toBe("https://example.com/docs?q=1");
  });

  it("keeps an address that has a scheme", () => {
    expect(normalizeUrl("http://localhost:3000")).toBe("http://localhost:3000");
    expect(normalizeUrl("mailto:me@example.com")).toBe("mailto:me@example.com");
  });

  it("leaves text that isn't an address alone", () => {
    expect(normalizeUrl("not an address")).toBe("not an address");
    expect(normalizeUrl("")).toBe("");
  });
});

describe("labelFromUrl", () => {
  it("names a site after its host", () => {
    expect(labelFromUrl("https://www.github.com/x")).toBe("github.com");
    expect(labelFromUrl("not a url")).toBe("");
  });
});

describe("stableJson", () => {
  it("ignores the order fields were set in, and fields left undefined", () => {
    expect(stableJson({ b: 1, a: { d: 2, c: [3, { f: 4, e: 5 }] } })).toBe(
      stableJson({ a: { c: [3, { e: 5, f: 4 }], d: 2 }, b: 1, z: undefined }),
    );
  });

  it("keeps array order", () => {
    expect(stableJson([1, 2])).not.toBe(stableJson([2, 1]));
  });
});

describe("groupPath", () => {
  it("names a group by the groups above it", () => {
    const root = tree();
    expect(groupPath(root, "h")).toBe("g › h");
    expect(groupPath(root, "root")).toBe("The wheel");
  });
});

describe("setPlatforms", () => {
  it("stores every system as none", () => {
    const item = leaf("a");
    setPlatforms(item, ["linux", "macos", "windows"]);
    expect(item.platforms).toBeUndefined();
  });

  it("stores a subset in a fixed order", () => {
    const item = leaf("a");
    setPlatforms(item, ["linux", "windows"]);
    expect(item.platforms).toEqual(["windows", "linux"]);
  });
});

describe("normalizeTree", () => {
  it("trims names and paths and drops empty optional fields", () => {
    const root = group("root", [
      { type: "website", id: "w", label: " Docs ", url: " https://example.com ", browser: " " },
      { type: "app", id: "a", label: "App", path: " C:\\app.exe ", args: ["--new", " ", ""], cwd: "" },
      { type: "path", id: "p", label: "P", path: "~", icon: "", platforms: [] },
      { type: "password", id: "k", label: "Bank", username: " ada ", secretRef: "r1" },
      { type: "password", id: "n", label: "Router", username: " ", secretRef: "r2" },
    ]);
    expect(normalizeTree(root).children).toEqual([
      { type: "website", id: "w", label: "Docs", url: "https://example.com" },
      { type: "app", id: "a", label: "App", path: "C:\\app.exe", args: ["--new"] },
      { type: "path", id: "p", label: "P", path: "~" },
      { type: "password", id: "k", label: "Bank", username: "ada", secretRef: "r1" },
      { type: "password", id: "n", label: "Router", secretRef: "r2" },
    ]);
  });

  it("leaves the original untouched", () => {
    const root = group("root", [{ type: "website", id: "w", label: " Docs ", url: "https://example.com" }]);
    normalizeTree(root);
    expect(root.children[0]!.label).toBe(" Docs ");
  });
});
