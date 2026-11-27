// The Vault tab's rules and wording, kept apart from the components so
// they're tested without a DOM.

import type { VaultError, VaultStatus } from "../shared/types";
import type { Strength } from "./strength";

/** A master password shorter than this is refused. */
export const MIN_MASTER_LENGTH = 8;

/**
 * Why a new master password can't be used, or null if it can. `strength`
 * is how guessable it is (`rateMasterPassword`), null when unknown.
 */
export function masterPasswordProblem(password: string, repeat: string, strength: Strength | null): string | null {
  // Counted in characters as people see them, not UTF-16 units.
  if ([...password].length < MIN_MASTER_LENGTH) return `Use at least ${MIN_MASTER_LENGTH} characters.`;
  if (strength?.level === "tooWeak") return strength.text;
  if (password !== repeat) return "The two passwords don't match.";
  return null;
}

/** What the vault's state means for the user, under the tab's heading. */
export function vaultSummary(status: VaultStatus, lockMinutes: number): string {
  switch (status.state) {
    case "missing":
      return "Not set up yet. Passwords you put on the wheel are kept here, encrypted with a master password.";
    case "locked":
      return "Locked. Unlock it here to add or change passwords. The wheel asks for the master password when you copy one.";
    case "unlocked": {
      const minutes = lockMinutes === 1 ? "1 minute" : `${lockMinutes} minutes`;
      return `Unlocked. It locks again after ${minutes} without use, when you lock the computer, and when it goes to sleep.`;
    }
    case "unreadable":
      return `${status.problem ?? "vrrl can't read its vault file."} The file is left as it is.`;
  }
}

/** A failed vault command's message, whatever was thrown. */
export function messageOf(error: unknown): string {
  const vaultError = error as Partial<VaultError> | undefined;
  return typeof vaultError?.message === "string" ? vaultError.message : String(error);
}
