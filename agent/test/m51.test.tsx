import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, TABLES, type VoiceStatus } from "@aisana/shared";
import VoiceSection from "../src/tabs/VoiceSection";
import SpeechLanguages from "../src/tabs/SpeechLanguages";
import VoiceHelp from "../src/tabs/VoiceHelp";
import UnheardBlock from "../src/tabs/UnheardBlock";

const READY: VoiceStatus = {
  state: "ready",
  hardware: { gpu: "RTX 3060", vramGb: 12, ramGb: 16 },
  model: "standard",
  downloadGb: 3.2,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: ["Default"],
  speechLangs: ["ru"],
  keepPhrases: false,
};

describe("T51.2 Voice speech languages & UnheardBlock", () => {
  it("renders the languages of speech with grades and sizes, up to three", () => {
    setLanguage("ru");
    const voiceHtml = renderToStaticMarkup(<VoiceSection initialStatus={READY} initialUnheardPhrases={[]} initialPhrasesInfo={{ on: false, files: 0, bytes: 0 }} />);
    expect(voiceHtml).toContain("Я говорю на");
    const html = renderToStaticMarkup(<SpeechLanguages status={READY} commands={false} onChange={() => {}} />);
    expect(html).toContain("На каких языках ты говоришь?");
    expect(html).toContain("Оценка <span>A</span> · 0,14 ГБ");
    expect(html).toContain("распознаёт слабо");
    expect(html.match(/role="checkbox" aria-checked="true"/g)).toHaveLength(1);
  });

  it("renders UnheardBlock with phrases, Teach button, keepPhrases switch, Open folder and Clear", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <UnheardBlock
        keepPhrases={true}
        onKeepPhrasesChange={() => {}}
        initialPhrases={[{ at: "2026-12-07T10:00:00Z", lang: "ru", heard: "ключи свет" }]}
        initialPhrasesInfo={{ on: true, files: 12, bytes: 1024 * 1024 * 2 }}
      />,
    );
    expect(html).toContain("Не поняла — научи");
    expect(html).toContain("ключи свет");
    expect(html).toContain("Это была команда…");
    expect(html).toContain("Сохранять фразы для улучшения распознавания");
    expect(html).toContain("Открыть папку");
    expect(html).toContain("Очистить");
  });

  it("renders phrase journal privacy note inside VoiceHelp", () => {
    setLanguage("ru");
    expect(renderToStaticMarkup(<VoiceHelp />)).toContain("Журнал фраз для обучения выключен по умолчанию");
    setLanguage("en");
    expect(renderToStaticMarkup(<VoiceHelp />)).toContain("The phrase learning journal is off by default");
  });

  it("has all T51.2 keys translated across all 11 languages", () => {
    const langs = Object.entries(TABLES);
    expect(langs).toHaveLength(11);
    for (const [lang, dict] of langs) {
      for (const key of [
        "voice.speech_langs_title",
        "voice.speech_langs_desc",
        "voice.speech_main",
        "voice.speech_weak",
        "voice.speech_grade",
        "voice.speech_ungraded",
        "voice.speech_size",
        "voice.speech_get",
        "about.models",
        "voice.unheard_title",
        "voice.unheard_empty",
        "voice.unheard_teach",
        "voice.unheard_pick_title",
        "voice.unheard_pick_search",
        "voice.keep_phrases_title",
        "voice.keep_phrases_desc",
        "voice.phrases_open",
        "voice.phrases_clear",
        "voice.phrases_usage",
        "voice.help_phrases_note",
      ]) {
        expect(dict[key], `${lang} missing ${key}`).toBeTruthy();
      }
    }
  });
});
