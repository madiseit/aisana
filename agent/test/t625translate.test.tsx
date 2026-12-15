import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@decka/shared";
import DictationBlock from "../src/tabs/DictationBlock";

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
    expect(html).toContain("As spoken");
    expect(html).toContain("over 8 seconds");
  });

  it("cannot be chosen in the mode Commands only, and says why", () => {
    setLanguage("en");
    const { html, button } = row(true);
    expect(button).toContain("disabled");
    expect(html).toContain("Needs Smart mode");
  });
});
