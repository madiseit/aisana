import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, type TaskCard } from "@aisana/shared";
import TalkTab from "../src/tabs/TalkTab";
import { replyOf } from "../src/TrayApp";

describe("T76.7 TalkTab waiting choices", () => {
  const baseStatus = {
    version: "0.98.0",
    focusApp: null,
    listening: { bind: "0.0.0.0", port: 9247 },
    lanIps: [],
    clients: [{ deviceId: "1", name: "Pixel 8", remote: "192.168.1.2", connectedAt: 0 }],
    usb: { enabled: false, adbFound: false, devices: [] },
    configDir: "",
  };

  const baseVoice = {
    state: "ready" as const,
    hardware: { ramGb: 16 },
    model: "standard" as const,
    downloadGb: 2.1,
    hotkey: ["ctrl", "alt", "space"],
    keepLoaded: true,
    unloadAfterMin: 0,
    speak: true,
    speechPercent: 105,
    phoneButton: true,
    smart: { ready: false, leftBytes: 0 }, mics: [],
    suggestLight: false,
    lightStt: false,
    suggestLightStt: false,
    autoLightStt: false,
  };

  it("shows a waiting choice question immediately in active feed without expanding history", () => {
    setLanguage("ru");
    const cards: TaskCard[] = [
      {
        id: "c-choice",
        source: "voice",
        heard: "Напомни в 6",
        state: "done",
        reply: "В 6 утра или вечера?",
        choices: {
          ask: "ask-half",
          items: [{ text: "Утра" }, { text: "Вечера" }],
        },
        steps: [],
        startedAt: Date.now(),
      },
    ];
    const html = renderToStaticMarkup(
      <TalkTab
        initialStatus={baseStatus}
        initialVoice={baseVoice}
        initialFace={{ state: "idle" }}
        initialCards={cards}
        initialShowOnly={false}
      />,
    );
    expect(html).toContain("talk-card");
    expect(html).not.toContain("talk-history-row");
    expect(html).toContain("В 6 утра или вечера?");
    expect(html).toContain("Утра");
    expect(html).toContain("Вечера");
    expect(html).toContain("Скажи или нажми");
  });

  it("gives the tray the number of the question and the id its buttons and cancel belong to", () => {
    const choices = { ask: "ask-half", items: [{ text: "Утра" }, { text: "Вечера" }] };
    expect(replyOf({ active: false, phase: "done", reply: "В 6 утра или вечера?", confirmId: "c1", choices })).toMatchObject({ mode: "choice", id: "c1", ask: "ask-half" });
  });

  it("keeps done card without choices inside single-line history", () => {
    setLanguage("ru");
    const cards: TaskCard[] = [
      {
        id: "c-plain",
        source: "voice",
        heard: "Открой Блокнот",
        state: "done",
        reply: "Открываю Блокнот",
        steps: [],
        startedAt: Date.now(),
      },
    ];
    const html = renderToStaticMarkup(
      <TalkTab
        initialStatus={baseStatus}
        initialVoice={baseVoice}
        initialFace={{ state: "idle" }}
        initialCards={cards}
        initialShowOnly={false}
      />,
    );
    expect(html).toContain("talk-history-row");
    expect(html).not.toContain("choice-options");
  });
});
