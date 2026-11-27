import { describe, expect, it } from "vitest";
import type { VaultStatus } from "../shared/types";
import type { Strength } from "./strength";
import { masterPasswordProblem, messageOf, vaultSummary } from "./vault";

const status = (state: VaultStatus["state"], problem: string | null = null): VaultStatus => ({
  state,
  stored: [],
  problem,
  path: "vault.bin",
});

describe("masterPasswordProblem", () => {
  const strong: Strength = { level: "strong", text: "Strong." };
  const tooWeak: Strength = { level: "tooWeak", text: "Too easy to guess. This is a commonly used password." };

  it("accepts eight characters typed twice", () => {
    expect(masterPasswordProblem("correct horse", "correct horse", strong)).toBeNull();
    expect(masterPasswordProblem("k7#Qm2vX", "k7#Qm2vX", strong)).toBeNull();
  });

  it("refuses a short one, counting characters rather than code units", () => {
    expect(masterPasswordProblem("1234567", "1234567", tooWeak)).toBe("Use at least 8 characters.");
    // Seven emoji are fourteen UTF-16 units.
    const seven = "🔑".repeat(7);
    expect(masterPasswordProblem(seven, seven, strong)).toBe("Use at least 8 characters.");
  });

  it("refuses one that's too easy to guess, saying why", () => {
    expect(masterPasswordProblem("password123", "password123", tooWeak)).toBe(tooWeak.text);
    expect(masterPasswordProblem("password123", "password12", tooWeak)).toBe(tooWeak.text);
  });

  it("allows a weak or fair one, which the field only warns about", () => {
    for (const level of ["weak", "fair"] as const) {
      expect(masterPasswordProblem("summer2019!", "summer2019!", { level, text: "" })).toBeNull();
    }
  });

  it("falls back to the length rule when the strength isn't known", () => {
    expect(masterPasswordProblem("12345678", "12345678", null)).toBeNull();
  });

  it("refuses two that don't match", () => {
    expect(masterPasswordProblem("correct horse", "correct hose", strong)).toBe("The two passwords don't match.");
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
