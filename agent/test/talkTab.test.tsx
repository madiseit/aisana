import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, type TaskCard } from "@aisana/shared";
import TalkTab from "../src/tabs/TalkTab";

describe("T71.3b TalkTab TaskCard feed", () => {
  const baseStatus = {
    version: "0.94.1",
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
    mics: [],
    suggestLight: false,
    lightStt: false,
    suggestLightStt: false,
    autoLightStt: false,
  };

  it("renders working/confirm/paused cards with Yes/Cancel/Stop, physicalOnly hint, and steps panel", () => {
    setLanguage("ru");
    const cards: TaskCard[] = [
      {
        id: "t1",
        source: "text",
        heard: "Оплати заказ на сайте",
        state: "confirm",
        confirm: { text: "Нажать «Оплатить 5 000 ₸»?", physicalOnly: true },
        steps: [
          { label: "Открыл браузер", state: "done" },
          { label: "Жду подтверждения оплаты", state: "running" },
          { label: "Готово", state: "pending" },
        ],
        startedAt: Date.now() - 60_000,
      },
      {
        id: "t2",
        source: "voice",
        heard: "Открой Chrome и найди билеты",
        state: "paused",
        replyKey: "voice.reply.task_paused",
        steps: [],
        startedAt: Date.now() - 120_000,
      },
    ];

    const html = renderToStaticMarkup(
      <TalkTab
        theme="dark"
        initialStatus={baseStatus}
        initialVoice={baseVoice}
        initialFace={{ state: "idle", level: 0 }}
        initialCards={cards}
      />,
    );

    expect(html).toContain("Оплати заказ на сайте");
    expect(html).toContain("Подтверди нажатием");
    expect(html).toContain("Да");
    expect(html).toContain("Отмена");
    expect(html).toContain("Стоп");
    expect(html).toContain("talk-steps-panel");
    expect(html).toContain("Открыл браузер");
    expect(html).toContain("На паузе");
    expect(html).not.toContain("talk.text_ipc_pending");
  });
});
