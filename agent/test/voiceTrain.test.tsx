import { renderToString } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { setLanguage, type VoiceStatus } from "@aisana/shared";
import FirstRun from "../src/tabs/FirstRun";
import VoiceSection from "../src/tabs/VoiceSection";
import VoiceTrainModal from "../src/tabs/VoiceTrainModal";

const readyVoice: VoiceStatus = {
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
  smart: { ready: false, leftBytes: 0 }, mics: ["USB Mic"],
};

describe("T47.2b Voice Training UI", () => {
  test("phrase stage renders progress '7 из 25', phrase card, mic level meter, Retry and Skip", () => {
    setLanguage("ru");
    const phrases = Array.from({ length: 25 }, (_, i) => ({
      id: i + 1,
      text: i === 6 ? "Aisana, открой Spotify" : `Команда ${i + 1}`,
      kind: (i < 5 ? "wake" : "command") as "wake" | "command",
    }));
    const html = renderToString(
      <VoiceTrainModal
        onClose={() => {}}
        initialPreview={{
          stage: "phrase",
          phrases,
          index: 6,
          level: 0.64,
          phraseState: "listening",
        }}
      />,
    );
    expect(html).toContain("7 из 25");
    expect(html).toContain("Aisana, открой Spotify");
    expect(html).toContain('aria-valuenow="64"');
    expect(html).toContain("Повторить");
    expect(html).toContain("Пропустить");
    expect(html).toContain("Сохранить записи для повторной настройки");
  });

  test("working stage renders RingFace in think state with learning text", () => {
    setLanguage("ru");
    const html = renderToString(
      <VoiceTrainModal onClose={() => {}} initialPreview={{ stage: "working" }} />,
    );
    expect(html).toContain("Aisana учится твоему голосу…");
    expect(html).toContain("ring-face");
  });

  test("result stage renders before/after/of counts and Done button", () => {
    setLanguage("ru");
    const html = renderToString(
      <VoiceTrainModal
        onClose={() => {}}
        initialPreview={{
          stage: "result",
          result: { before: 15, after: 23, of: 25 },
        }}
      />,
    );
    expect(html).toContain("23 / 25");
    expect(html).toContain("Aisana теперь лучше знает твой голос: понимает 23 из 25 фраз (было 15)");
    expect(html).toContain("Готово");
  });

  test("error stage renders visible error banner", () => {
    setLanguage("en");
    const html = renderToString(
      <VoiceTrainModal
        onClose={() => {}}
        initialPreview={{ stage: "phrase", error: "voice_train_start is not available" }}
      />,
    );
    expect(html).toContain("voice_train_start is not available");
  });

  test("VoiceSection and FirstRun expose voice training when ready", () => {
    setLanguage("ru");
    const secHtml = renderToString(
      <VoiceSection
        initialStatus={readyVoice}
        initialTrainStatus={{ trained: true, at: 1733200000000, keptRecordings: 3 }}
      />,
    );
    expect(secHtml).toContain("Научи Aisana своему голосу");
    expect(secHtml).toContain("Сохранено записей на ПК: 3");
    expect(secHtml).toContain("Повторить");

    const wizHtml = renderToString(
      <FirstRun
        onClose={() => {}}
        startStep={2}
        initialVoiceStatus={readyVoice}
      />,
    );
    expect(wizHtml).toContain("Научи Aisana своему голосу");
    expect(wizHtml).toContain("Необязательно · ≈ 3 минуты");
  });
});
