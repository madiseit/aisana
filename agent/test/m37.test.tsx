import { createElement, type FunctionComponent } from "react";
import { renderToString } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { setLanguage, type VoiceStatus } from "@aisana/shared";
import FirstRun from "../src/tabs/FirstRun";
import VoiceSection from "../src/tabs/VoiceSection";
import { etaText, secondsLeft } from "../src/tabs/downloadEta";
import { ProblemReport } from "../src/tabs/MoreTab";

const voice: VoiceStatus = {
  state: "off",
  hardware: { gpu: "RTX 2060 SUPER", vramGb: 8, ramGb: 16 },
  model: "standard",
  downloadGb: 4.089408052,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: [],
};
const downloading: VoiceStatus = { ...voice, state: "downloading", progress: { done: 1.0e9, total: 4.1e9 } };
const wizard = (step: number, status: VoiceStatus) => renderToString(createElement(FirstRun, { onClose: () => {}, startStep: step, initialVoiceStatus: status }));

describe("T37.1 the first ten minutes of a newcomer", () => {
  test("the time left comes from the speed that was watched", () => {
    setLanguage("en");
    // 10 s, 100 MB gained, 900 MB to go: 90 s.
    expect(secondsLeft({ done: 0, at: 0 }, { done: 100e6, at: 10_000 }, 1000e6)).toBe(90);
    expect(secondsLeft({ done: 0, at: 0 }, { done: 100e6, at: 2_000 }, 1000e6)).toBeNull();
    expect(secondsLeft({ done: 5, at: 0 }, { done: 5, at: 20_000 }, 10)).toBeNull();
    expect(etaText(null)).toBe("");
    expect(etaText(59)).toBe("Less than a minute left");
    expect(etaText(90)).toBe("About 2 min left");
  });

  test("the pairing step says where the phone app comes from", () => {
    setLanguage("ru");
    // T71.4d (item 5): the line about the app moved into the empty list of phones, as a link.
    expect(wizard(1, voice)).toContain("Приложение для телефона — на странице загрузки");
  });

  test("a running download says that the guide can go on, and can be paused", () => {
    setLanguage("ru");
    const step = wizard(2, downloading);
    expect(step).toContain("скачивание идёт в фоне");
    expect(step).toContain("Приостановить");
    expect(step).toContain("Скачанное сохраняется");
  });

  test("the last step does not claim that all is set while voice is off or still downloading", () => {
    setLanguage("ru");
    expect(wizard(3, voice)).toContain("Голос выключен");
    expect(wizard(3, downloading)).toContain("Голос ещё скачивается: 1,0 из 4,1 ГБ");
    expect(wizard(3, { ...voice, state: "ready" })).toContain("Нажми Ctrl");
    for (const status of [voice, downloading]) expect(wizard(3, status)).not.toContain("Всё настроено");
  });

  test("the size of the download is shown rounded", () => {
    setLanguage("ru");
    const html = renderToString(createElement(VoiceSection as FunctionComponent<{ initialStatus: unknown }>, { initialStatus: voice }));
    expect(html).toContain("4,1 ГБ");
    expect(html).not.toContain("4.089");
  });
});

describe("T37.3 report a problem", () => {
  test("the content is shown before it can be saved, with the word that nothing is sent", () => {
    setLanguage("ru");
    const closed = renderToString(createElement(ProblemReport as FunctionComponent<{ initialFiles?: unknown }>, {}));
    expect(closed).toContain("Сообщить о проблеме");
    expect(closed).not.toContain("Сохранить отчёт о проблеме");
    const shown = renderToString(createElement(ProblemReport as FunctionComponent<{ initialFiles?: unknown }>, { initialFiles: [{ name: "aisana.log", text: "INFO listening" }] }));
    expect(shown).toContain("aisana.log");
    expect(shown).toContain("INFO listening");
    expect(shown).toContain("Никуда не отправляется");
    expect(shown).toContain("Сохранить отчёт о проблеме");
  });
});
