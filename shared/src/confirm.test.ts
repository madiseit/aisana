import { describe, expect, it } from "vitest";
import { CONFIRM_ACTIONS, DEFAULT_CONFIRM_ACTION } from "./confirm";
import { ar, de, en, es, fr, hi, ja, kk, pt, ru, zh } from "./i18n";

const DICTIONARIES = { en, ru, de, es, fr, pt, kk, zh, ja, hi, ar };
const ACTIONS = [...new Set([...Object.values(CONFIRM_ACTIONS), DEFAULT_CONFIRM_ACTION, "common.cancel"])];

/** T75.7: the line under a card quotes the words of its buttons, so the PC must take exactly those. */
describe("the words of the buttons of a card", () => {
  it.each(Object.entries(DICTIONARIES))("%s: the label comes first", (lang, words) => {
    const dictionary = words as Record<string, string>;
    for (const action of ACTIONS) {
      expect(dictionary[`voice.word.${action}`]?.split("|")[0], action).toBe(dictionary[action]!.toLocaleLowerCase(lang));
    }
  });
});
