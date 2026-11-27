import { describe, expect, it } from "vitest";
import type { VaultStatus } from "../shared/types";
import { masterPasswordProblem, messageOf, vaultSummary } from "./vault";

const status = (state: VaultStatus["state"], problem: string | null = null): VaultStatus => ({
  state,
  stored: [],
  problem,
  path: "vault.bin",
});

describe("masterPasswordProblem", () => {
  it("accepts eight characters typed twice", () => {
    expect(masterPasswordProblem("correct horse", "correct horse")).toBeNull();
    expect(masterPasswordProblem("12345678", "12345678")).toBeNull();
  });

  it("refuses a short one, counting characters rather than code units", () => {
    expect(masterPasswordProblem("1234567", "1234567")).toBe("Use at least 8 characters.");
    // Seven emoji are fourteen UTF-16 units.
    const seven = "🔑".repeat(7);
    expect(masterPasswordProblem(seven, seven)).toBe("Use at least 8 characters.");
  });

  it("refuses two that don't match", () => {
    expect(masterPasswordProblem("correct horse", "correct hose")).toBe("The two passwords don't match.");
  });
});

describe("vaultSummary", () => {
  it("says when an unlocked vault locks again", () => {
    expect(vaultSummary(status("unlocked"), 15)).toBe(
      "Unlocked. It locks again after 15 minutes without use, when you lock the computer, and when it goes to sleep.",
    );
    expect(vaultSummary(status("unlocked"), 1)).toContain("after 1 minute without use");
  });

  it("explains a vault that can't be read, and that it's left alone", () => {
    expect(vaultSummary(status("unreadable", "vrrl can't read its vault file: it's cut short."), 15)).toBe(
      "vrrl can't read its vault file: it's cut short. The file is left as it is.",
    );
  });

  it("invites setting one up when there's none", () => {
    expect(vaultSummary(status("missing"), 15)).toMatch(/^Not set up yet\./);
  });
});

describe("messageOf", () => {
  it("shows a vault error's own message", () => {
    expect(messageOf({ kind: "wrongPassword", message: "Wrong master password. Try again." })).toBe(
      "Wrong master password. Try again.",
    );
  });

  it("falls back to the thrown value", () => {
    expect(messageOf("the IPC broke")).toBe("the IPC broke");
  });
});
