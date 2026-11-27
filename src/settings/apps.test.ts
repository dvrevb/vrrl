import { describe, expect, it } from "vitest";
import type { InstalledApp } from "../shared/types";
import { filterApps } from "./apps";

const app = (name: string): InstalledApp => ({ name, path: `shell:AppsFolder\\${name}` });
const names = (apps: InstalledApp[]) => apps.map((a) => a.name);

const apps = [app("Calculator"), app("Paint"), app("Snipping Tool"), app("Task Manager"), app("Visual Studio Code")];

describe("filterApps", () => {
  it("lists every app for an empty search", () => {
    expect(filterApps(apps, "  ")).toEqual(apps);
  });

  it("matches part of a name, ignoring case", () => {
    expect(names(filterApps(apps, "CODE"))).toEqual(["Visual Studio Code"]);
  });

  it("needs every word to match, in any order", () => {
    expect(names(filterApps(apps, "code visual"))).toEqual(["Visual Studio Code"]);
    expect(names(filterApps(apps, "code paint"))).toEqual([]);
  });

  it("puts names that start with the search first", () => {
    expect(names(filterApps(apps, "t"))).toEqual(["Task Manager", "Calculator", "Paint", "Snipping Tool", "Visual Studio Code"]);
  });
});
