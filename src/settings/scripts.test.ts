import { describe, expect, it } from "vitest";
import type { Item, Shell } from "../shared/types";
import { mayBeBlockedByPolicy } from "./scripts";

const script = (shell: Shell, runs: "file" | "command"): Item => ({
  type: "script",
  id: "s",
  label: "Backup",
  shell,
  ...(runs === "file" ? { file: "C:\\Scripts\\backup.ps1" } : { command: "Get-Date" }),
  showWindow: false,
});

describe("mayBeBlockedByPolicy", () => {
  it("warns about a script file run by Windows PowerShell", () => {
    expect(mayBeBlockedByPolicy(script("powershell", "file"))).toBe(true);
  });

  it("warns as soon as the item is set to run a file, before a path is entered", () => {
    expect(mayBeBlockedByPolicy({ ...script("powershell", "file"), file: "" } as Item)).toBe(true);
  });

  it("doesn't warn about commands, which the policy doesn't cover", () => {
    expect(mayBeBlockedByPolicy(script("powershell", "command"))).toBe(false);
  });

  it("doesn't warn about other shells", () => {
    expect(mayBeBlockedByPolicy(script("pwsh", "file"))).toBe(false);
    expect(mayBeBlockedByPolicy(script("cmd", "file"))).toBe(false);
    expect(mayBeBlockedByPolicy(script("bash", "file"))).toBe(false);
  });

  it("doesn't warn about other items", () => {
    expect(mayBeBlockedByPolicy({ type: "path", id: "p", label: "Scripts", path: "C:\\Scripts" })).toBe(false);
  });
});
