// How guessable a new master password is, for the Vault tab. zxcvbn
// (zxcvbn-ts) estimates the guesses an attacker would need, knowing common
// passwords, words, names, keyboard patterns, dates and l33t swaps. Its
// dictionaries are large, so they load the first time they're needed, not
// with the page.

import type { ZxcvbnResult } from "@zxcvbn-ts/core";

export type StrengthLevel = "tooWeak" | "weak" | "fair" | "strong";

export interface Strength {
  level: StrengthLevel;
  /** A sentence or two for under the field. Never quotes the password. */
  text: string;
}

/** As much of zxcvbn's answer as a rating needs. */
export type Estimate = Pick<ZxcvbnResult, "score" | "feedback">;

/** Words a master password shouldn't lean on, besides the dictionaries. */
const USER_INPUTS = ["vrrl"];

/**
 * zxcvbn's score, read for a stolen vault.bin, where every guess costs a
 * full Argon2id derivation (zxcvbn's "offline, slow hash" case):
 * - 0–1, under about a million guesses: refused.
 * - 2, under about 10⁸: allowed, with a warning.
 * - 3, under about 10¹⁰: allowed.
 * - 4: strong.
 */
export function strengthOf(estimate: Estimate): Strength {
  const { warning, suggestions } = estimate.feedback;
  const say = (...parts: (string | null | undefined)[]) => parts.filter(Boolean).join(" ");
  switch (estimate.score) {
    case 0:
    case 1:
      return { level: "tooWeak", text: say("Too easy to guess.", warning, suggestions[0]) };
    case 2:
      return {
        level: "weak",
        text: say("Weak. Someone with a copy of the vault file could guess it.", warning ?? suggestions[0]),
      };
    case 3:
      return { level: "fair", text: "Fair. Another word or two would make it strong." };
    case 4:
      return { level: "strong", text: "Strong." };
  }
}

type Check = (password: string) => Estimate;

let estimator: Promise<Check> | null = null;

/** zxcvbn with its dictionaries, loaded once. Call it early to warm it. */
export function loadEstimator(): Promise<Check> {
  estimator ??= (async () => {
    const [{ ZxcvbnFactory }, common, en] = await Promise.all([
      import("@zxcvbn-ts/core"),
      import("@zxcvbn-ts/language-common"),
      import("@zxcvbn-ts/language-en"),
    ]);
    const zxcvbn = new ZxcvbnFactory({
      translations: en.translations,
      graphs: common.adjacencyGraphs,
      dictionary: { ...common.dictionary, ...en.dictionary },
      // Catches near misses of common passwords ("passw0rd1!").
      useLevenshteinDistance: true,
    });
    const check: Check = (password) => zxcvbn.check(password, USER_INPUTS);
    return check;
  })().catch((e: unknown) => {
    estimator = null;
    throw e;
  });
  return estimator;
}

/**
 * How guessable `password` is, or null when it's empty or the estimator
 * couldn't load. Then only the length rule applies.
 */
export async function rateMasterPassword(password: string): Promise<Strength | null> {
  if (!password) return null;
  try {
    return strengthOf((await loadEstimator())(password));
  } catch (e) {
    console.warn("Couldn't rate the master password:", e);
    return null;
  }
}
