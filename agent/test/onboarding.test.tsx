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

describe("T80.17 single-screen PC first-run wizard", () => {
  test("renders one quiet screen with ring, greeting, Download · size, Later, collapsed Other options, and no step bar", () => {
    setLanguage("ru");

    const step0 = renderToString(createElement(FirstRun, { onClose: () => {}, startStep: 0, initialVoiceStatus: mockVoice }));
    expect(step0).not.toContain("wizard-steps-bar");
    expect(step0).toContain("Привет, я Aisana");
    expect(step0).toContain("Скачать голос · 3,2 ГБ");
    expect(step0).toContain("Позже");
    expect(step0).toContain("Другие варианты");
    expect(step0).toContain("Рекомендуется");
    expect(step0).not.toContain("Подключить первый телефон");
    expect(step0).not.toContain("Пропустить");
    expect(step0).not.toContain("Дальше");

    const step2 = renderToString(createElement(FirstRun, { onClose: () => {}, startStep: 2, initialVoiceStatus: mockVoice }));
    expect(step2).toContain("Привет, я Aisana");
    expect(step2).toContain("Скачать голос · 3,2 ГБ");
  });
});
