import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { setLanguage, t } from "@aisana/shared";

const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8");

describe("T72.R assistant page fixes", () => {
  it("declines «Не трогать · N программ» by Russian plural rules", () => {
    setLanguage("ru");
    const text = (count: number) => t("assistant.dont_touch_summary", { count });
    expect(text(1)).toBe("Не трогать · 1 программа");
    expect(text(2)).toBe("Не трогать · 2 программы");
    expect(text(5)).toBe("Не трогать · 5 программ");
    expect(text(11)).toBe("Не трогать · 11 программ");
    expect(text(21)).toBe("Не трогать · 21 программа");
    setLanguage("en");
    expect(t("assistant.dont_touch_summary", { count: 1 })).toBe("Don't touch · 1 app");
    expect(t("assistant.dont_touch_summary", { count: 3 })).toBe("Don't touch · 3 apps");
  });

  it("an example only fills the input: the page never sends it itself", () => {
    const page = read("../src/tabs/AssistantPage.tsx");
    expect(page).not.toContain('"voice_text"');
    expect(page).toContain("prefill={prefill}");
    const composer = read("../src/ui/VoiceComposer.tsx");
    expect(composer).toMatch(/setDraft\(prefill\.text\);[\s\S]*inputRef\.current\?\.focus\(\)/);
  });

  it("pins the composer to the bottom of the window", () => {
    const css = read("../src/styles.css");
    const dock = css.match(/\.assistant-composer-dock \{([^}]*)\}/);
    expect(dock?.[1]).toContain("position: sticky");
    expect(dock?.[1]).toContain("bottom: 0");
  });
});
