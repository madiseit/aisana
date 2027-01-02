// T80.19: the better recognition of Russian (GigaAM) for a voice that is there already: a quiet offer with its size,
// never a download by itself, and its progress while voice stays on.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage, type Language, type VoiceStatus } from "@aisana/shared";
import VoiceSection from "../src/tabs/VoiceSection";
import VoiceDownloadBar from "../src/ui/VoiceDownloadBar";

const READY: VoiceStatus = {
  state: "ready",
  hardware: { ramGb: 32 },
  model: "standard",
  downloadGb: 0.39,
  smart: { ready: false, leftBytes: 2_600_000_000 },
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  mics: ["Microphone (USB)"],
  speechLangs: ["ru"],
};
const OFFERED: VoiceStatus = { ...READY, recognitionUpgradeBytes: 247_400_177 };
const COMING: VoiceStatus = { ...OFFERED, recognitionUpgradeProgress: { done: 100_000_000, total: 247_400_177, langs: ["ru"] } };

const bar = (voice: VoiceStatus) => renderToStaticMarkup(<VoiceDownloadBar voice={voice} onDownload={() => {}} onPause={() => {}} />);
const langsRow = (voice: VoiceStatus) =>
  renderToStaticMarkup(<VoiceSection initialStatus={voice} />).match(/id="section-voice-langs-main"[\s\S]*?id="section-voice-mic"/)?.[0] ?? "";

describe("T80.19 the offer of the better recognition", () => {
  it("is quiet in Talk, with its size, and can be closed", () => {
    setLanguage("ru");
    const html = bar(OFFERED);
    expect(html).toContain("Русскую речь можно распознавать точнее");
    expect(html).toContain("Скачать · 0,25 ГБ");
    expect(html).toContain('aria-label="Закрыть"');
    expect(html).not.toContain("btn-primary");
    expect(bar(READY)).toBe("");
  });

  it("shows the download in Talk with a pause", () => {
    setLanguage("ru");
    const html = bar(COMING);
    expect(html).toContain("0,10 из 0,25 ГБ");
    expect(html).toContain("Пауза");
  });

  it("stands under the languages of speech in the voice settings", () => {
    setLanguage("ru");
    const offered = langsRow(OFFERED);
    expect(offered).toContain("Русскую речь можно распознавать точнее");
    expect(offered).toContain("Скачать · 0,25 ГБ");
    const coming = langsRow(COMING);
    expect(coming).toContain("0,10 из 0,25 ГБ");
    expect(coming).toContain("Пауза");
    expect(langsRow(READY)).not.toContain("Скачать");
  });

  it("is said in all 11 languages", () => {
    const langs: Language[] = ["ru", "en", "kk", "de", "es", "fr", "pt", "ar", "hi", "ja", "zh"];
    const said = new Set(
      langs.map((lang) => {
        setLanguage(lang);
        return bar(OFFERED).match(/<span class="voice-dl-text">([^<]*)</)?.[1];
      }),
    );
    expect(said.size).toBe(11);
    setLanguage("ru");
  });
});
