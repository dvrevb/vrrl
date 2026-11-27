import { describe, expect, it } from "vitest";
import { rateMasterPassword, strengthOf, type Estimate } from "./strength";

const estimate = (score: Estimate["score"], warning: string | null = null, suggestions: string[] = []): Estimate => ({
  score,
  feedback: { warning, suggestions },
});

describe("strengthOf", () => {
  it("calls scores 0 and 1 too easy to guess, saying why and what to do", () => {
    const why = estimate(1, "This is a commonly used password.", ["Add more words that are less common.", "Other."]);
    expect(strengthOf(why)).toEqual({
      level: "tooWeak",
      text: "Too easy to guess. This is a commonly used password. Add more words that are less common.",
    });
    expect(strengthOf(estimate(0)).level).toBe("tooWeak");
    expect(strengthOf(estimate(0)).text).toBe("Too easy to guess.");
  });

  it("warns at score 2 with one reason, the warning before a suggestion", () => {
    expect(strengthOf(estimate(2, "Dates are easy to guess.", ["Avoid dates."]))).toEqual({
      level: "weak",
      text: "Weak. Someone with a copy of the vault file could guess it. Dates are easy to guess.",
    });
    expect(strengthOf(estimate(2, null, ["Avoid dates."])).text).toBe(
      "Weak. Someone with a copy of the vault file could guess it. Avoid dates.",
    );
  });

  it("calls score 3 fair and score 4 strong", () => {
    expect(strengthOf(estimate(3))).toEqual({ level: "fair", text: "Fair. Another word or two would make it strong." });
    expect(strengthOf(estimate(4))).toEqual({ level: "strong", text: "Strong." });
  });
});

describe("rateMasterPassword", () => {
  it("rates nothing when the field is empty", async () => {
    expect(await rateMasterPassword("")).toBeNull();
  });

  it.each(["password123", "qwertyuiop", "11111111", "passw0rd1!", "vrrlvrrl"])(
    "finds %s too easy to guess",
    async (password) => {
      const strength = await rateMasterPassword(password);
      expect(strength?.level).toBe("tooWeak");
      expect(strength?.text).not.toContain(password);
    },
  );

  it("finds a passphrase of uncommon random words strong", async () => {
    expect((await rateMasterPassword("plinth marmot cobalt drizzle sienna"))?.level).toBe("strong");
  });
});
