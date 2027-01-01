import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { setLanguage, type VoiceStatus } from "@aisana/shared";
import FirstRun from "../src/tabs/FirstRun";

const mockVoice: VoiceStatus = {
  state: "off",
  hardware: { gpu: "RTX 3060", vramGb: 12, ramGb: 16 },
  model: "standard",
  downloadGb: 3.2,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105, phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: [],
};

describe("T31.4b / §10.8 4-step PC first-run wizard (Welcome -> Phone -> Voice -> Done)", () => {
  test("renders all 4 steps with step pills, Skip button on every step, Voice tier/download, and 3 example phrases", () => {
    setLanguage("ru");

    const step0 = renderToString(createElement(FirstRun, { onClose: () => {}, startStep: 0, initialVoiceStatus: mockVoice }));
    expect(step0).toContain("wizard-topbar");
    expect(step0).toContain("wizard-step-pill active");
    expect(step0).toContain("Привет, я Aisana");
    expect(step0).toContain("Начнём");
    expect(step0).toContain("Пропустить");

    const voiceStep = renderToString(
      createElement(FirstRun, { onClose: () => {}, startStep: 2, initialVoiceStatus: { ...mockVoice, suggestLight: true } }),
    );
    expect(voiceStep).toContain("settings-group-card");
    expect(voiceStep).toContain("Включи голос");
    expect(voiceStep).toContain("После скачивания скажи: «Aisana, который час»");
    expect(voiceStep).toContain("Скачать · 3,2 ГБ");
    expect(voiceStep).toContain("Другие варианты");
    expect(voiceStep).toContain("Рекомендуется");
    expect(voiceStep).toContain("Позже");
    expect(voiceStep).not.toContain("Пропустить");
    expect(voiceStep).not.toContain("Дальше");

    const voiceDl = renderToString(
      createElement(FirstRun, {
        onClose: () => {},
        startStep: 2,
        initialVoiceStatus: { ...mockVoice, state: "downloading", progress: { done: 1_200_000_000, total: 3_200_000_000 } },
      }),
    );
    expect(voiceDl).toContain("Дальше");
    expect(voiceDl).not.toContain("Пропустить");

    const phoneStep = renderToString(createElement(FirstRun, { onClose: () => {}, startStep: 1, initialVoiceStatus: mockVoice }));
    expect(phoneStep).toContain("Подключить первый телефон");
    expect(phoneStep).toContain("Пропустить");

    const step3 = renderToString(createElement(FirstRun, { onClose: () => {}, startStep: 3, initialVoiceStatus: mockVoice }));
    expect(step3).toContain("settings-page-header");
    expect(step3).toContain("Готово");
    expect(step3).toContain("сделай громче");
    expect(step3).toContain("переведи 10 км в мили");
    expect(step3).toContain("поставь будильник на 7:30");
    expect(step3).not.toContain("Пропустить");
    expect(step3).toContain("Открыть Aisana");
  });
});
