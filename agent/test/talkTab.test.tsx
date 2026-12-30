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
    smart: { ready: false, leftBytes: 0 }, mics: [],
    suggestLight: false,
    lightStt: false,
    suggestLightStt: false,
    autoLightStt: false,
  };

  it("follows DESIGN §14: quiet cards, verb+object confirm only in steps panel, single-line history, no Yes/pills", () => {
    setLanguage("ru");
    const cards: TaskCard[] = [
      {
        id: "t1",
        source: "text",
        heard: "Оплати заказ на сайте",
        state: "confirm",
        confirm: { text: "Нажать кнопку «Оплатить 12 400 ₸» в браузере?", physicalOnly: true },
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
      {
        id: "t3",
        source: "phone",
        heard: "Поставь громкость 40",
        state: "done",
        reply: "Готово.",
        steps: [],
        startedAt: Date.now() - 300_000,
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
    // Verb + object confirmation button, never "Да".
    expect(html).toContain(">Оплатить 12 400 ₸</button>");
    expect(html).not.toContain(">Да</button>");
    expect(html).toContain(">Отмена</button>");
    // Confirmation is rendered ONCE (inside steps panel), not duplicated in the feed card, and no second "ждёт ответа →" line.
    expect(html.split("talk-confirm-block")).toHaveLength(2);
    expect(html).not.toContain("ждёт ответа →");
    expect(html).not.toContain("Нажать кнопку «Оплатить 12 400 ₸» в браузере?");
    // Single orb on Talk (the 32 px voice button in composer), no "Сказать" button, text "Остановить" button.
    expect(html.split("ring-face-canvas")).toHaveLength(2);
    expect(html).not.toContain(">Сказать</button>");
    expect(html).toContain(">Остановить</button>");
    expect(html).toContain("talk-steps-progress-fill");
    expect(html).toContain("talk-history-row");
    expect(html).not.toContain("talk-pill");
    expect(html).toContain("talk-status-dot");
    expect(html).toContain("Продолжить");
    expect(html).toContain("Говорить — или скажи «Айсана»");
    expect(html).toContain("Что я умею");
    expect(html).not.toContain("Не нажимать самой");
    expect(html).not.toContain("Объясни экран");
  });

  it("returns confirmation buttons to the card when the steps panel is closed (T71.4b.2)", () => {
    setLanguage("ru");
    const cards: TaskCard[] = [
      {
        id: "t1",
        source: "text",
        heard: "Оплати заказ на сайте",
        state: "confirm",
        confirm: { text: "Нажать кнопку «Оплатить 12 400 ₸» в браузере?", physicalOnly: true },
        steps: [
          { label: "Открыл браузер", state: "done" },
          { label: "Жду подтверждения", state: "running" },
        ],
        startedAt: Date.now() - 60_000,
      },
    ];
    const html = renderToStaticMarkup(
      <TalkTab
        theme="dark"
        initialStatus={baseStatus}
        initialVoice={baseVoice}
        initialFace={{ state: "idle", level: 0 }}
        initialCards={cards}
        initialShowOnly={true}
        initialStepsDismissedId="t1"
      />,
    );
    expect(html).not.toContain("talk-steps-panel");
    expect(html).toContain(">Оплатить 12 400 ₸</button>");
    expect(html).toContain("Подтверди нажатием");
    expect(html).not.toContain("Не нажимать самой");
  });
});
