import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, type Language } from "@aisana/shared";
import VoiceHelp, {
  getExamplesForCategory,
  VOICE_HELP_CATEGORIES,
  VOICE_HELP_TABLES,
} from "./VoiceHelp";
import en from "../../../shared/voice/en.json";
import ru from "../../../shared/voice/ru.json";
import kk from "../../../shared/voice/kk.json";

describe("VoiceHelp 'What you can say' (T21.6b / T50.3)", () => {
  it("extracts examples for Apps category in English", () => {
    const examples = getExamplesForCategory(en, ["open_app", "close_app", "switch_app"], 3);
    expect(examples.length).toBeGreaterThanOrEqual(2);
    expect(examples.some((ex) => ex.toLowerCase().includes("calculator"))).toBe(true);
  });

  it("extracts examples for Media category in Russian", () => {
    const examples = getExamplesForCategory(ru, ["volume", "media"], 3);
    expect(examples.length).toBeGreaterThanOrEqual(2);
    expect(examples.some((ex) => ex.includes("громче") || ex.includes("пауза") || ex.includes("музыку"))).toBe(true);
  });

  it("extracts examples for System category in Kazakh", () => {
    const examples = getExamplesForCategory(kk, ["timer", "system"], 3);
    expect(examples.length).toBeGreaterThanOrEqual(2);
    expect(examples.some((ex) => ex.includes("таймер") || ex.includes("құлыптау"))).toBe(true);
  });

  it("extracts 3 resolved examples for every M50 + M52 group across all 11 languages", () => {
    expect(VOICE_HELP_CATEGORIES).toHaveLength(12);
    const langs = Object.keys(VOICE_HELP_TABLES) as Language[];
    expect(langs).toHaveLength(11);
    for (const lang of langs) {
      const table = VOICE_HELP_TABLES[lang]!;
      for (const cat of VOICE_HELP_CATEGORIES) {
        const examples = getExamplesForCategory(table, cat.tools, 3);
        expect(examples, `${lang}/${cat.id}`).toHaveLength(3);
        for (const ex of examples) {
          expect(ex, `${lang}/${cat.id} empty`).toBeTruthy();
          expect(ex, `${lang}/${cat.id} unresolved placeholder: ${ex}`).not.toMatch(/\{[a-z_]+\}/);
        }
      }
    }
  });

  it("renders all 12 localized group headings in ru and en", () => {
    setLanguage("ru");
    const ruHtml = renderToStaticMarkup(createElement(VoiceHelp));
    expect(ruHtml).toContain("Что я умею");
    for (const title of [
      "Правка",
      "Браузер",
      "Окна",
      "Система",
      "Настройки",
      "Сайты",
      "Медиа",
      "Информация",
      "Рабочие столы",
      "Звук",
      "Будильник и секундомер",
      "Перевод единиц",
    ]) {
      expect(ruHtml).toContain(title);
    }

    setLanguage("en");
    const enHtml = renderToStaticMarkup(createElement(VoiceHelp));
    expect(enHtml).toContain("What I can do");
    for (const title of [
      "Edit",
      "Browser",
      "Windows",
      "System",
      "Settings",
      "Sites",
      "Media",
      "Info",
      "Desktops",
      "Sound",
      "Alarm &amp; stopwatch",
      "Unit conversion",
    ]) {
      expect(enHtml).toContain(title);
    }
  });
});
