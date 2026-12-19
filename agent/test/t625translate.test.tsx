import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import DictationBlock, { translateLine } from "../src/tabs/DictationBlock";

const SETTINGS = { trigger: { kind: "doubleCtrl" as const }, mode: "clean" as const, dictionary: [] };

// T62.5: the translation of a dictation needs the model of the mode "Smart".
describe("Translate a dictation (More -> Voice -> Dictation)", () => {
  const row = (noAi: boolean) => {
    const html = renderToStaticMarkup(<DictationBlock noAi={noAi} initialSettings={SETTINGS} />);
    const button = /<button[^>]*aria-label="Translate into"[^>]*>/.exec(html)?.[0] ?? "";
    return { html, button };
  };

  it("is chosen in the mode Smart and says what happens after 8 seconds", () => {
    setLanguage("en");
    const { html, button } = row(false);
    expect(button).not.toBe("");
    expect(button).not.toContain("disabled");
    expect(html).not.toContain("As spoken");
    expect(html).toContain("Dictation with translation");
    expect(html).toContain("over 8 seconds");
  });

  it("cannot be chosen in the mode Commands only, and says why", () => {
    setLanguage("en");
    const { html, button } = row(true);
    expect(button).toContain("disabled");
    expect(html).toContain("Needs Smart mode");
  });

  // T62.F (DATA_MODEL.md 23): the line of the window, in every language, with the hotkey and the language.
  it("says how the dictation with translation starts and where it goes", () => {
    setLanguage("en");
    expect(translateLine("double_shift", null)).toBe("Dictation with translation: double Shift → English");
    expect(translateLine("double_shift", "de")).toContain("Deutsch");
    expect(translateLine(["ctrl", "alt", "t"], "fr")).toContain("Ctrl+Alt+T");
    expect(translateLine(null, "fr")).toBe("Dictation with translation: off");
    setLanguage("ru");
    expect(translateLine("double_shift", null)).toBe("Диктовка с переводом: двойной Shift → English");
    setLanguage("en");
  });
});