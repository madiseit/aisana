import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, test, vi } from "vitest";
import { setLanguage, type Automation } from "@aisana/shared";
import SchedulesTab from "../src/tabs/SchedulesTab";
import ScheduleTalkCards from "../src/tabs/ScheduleTalkCards";
import { createMemorySchedulesTransport, SCHEDULES_ENABLED } from "../src/tabs/schedulesIpc";
import TasksTab from "../src/tabs/TasksTab";

const APPS = [
  { id: "outlook", name: "Outlook" },
  { id: "chrome", name: "Chrome" },
];
const MODES = [{ id: "work", name: "Работа" }];
const AUDIO = [{ id: "sony", name: "Sony WH-1000XM5", connected: false }];
const NOW = new Date("2026-12-26T12:00:00");

describe("T75.4 SchedulesTab", () => {
  test("T75.4: the tab is on, and the gate still hides it", () => {
    setLanguage("ru");
    expect(SCHEDULES_ENABLED).toBe(true);
    expect(renderToStaticMarkup(<TasksTab />)).toContain("Расписания");
    const htmlHidden = renderToStaticMarkup(<TasksTab initialFilter="schedules" schedulesEnabled={false} />);
    expect(htmlHidden).not.toContain("Расписания");
    const htmlShown = renderToStaticMarkup(
      <TasksTab
        initialFilter="schedules"
        schedulesEnabled
        schedulesProps={{
          initialItems: [],
          initialApps: APPS,
          initialModes: MODES,
          initialAudioDevices: AUDIO,
          now: NOW,
        }}
      />,
    );
    expect(htmlShown).toContain("Расписания");
    expect(htmlShown).toContain("Пока нет расписаний");
  });

  test("empty state renders three clickable owner examples", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <SchedulesTab initialItems={[]} initialApps={APPS} initialModes={MODES} initialAudioDevices={AUDIO} now={NOW} />,
    );
    expect(html).toContain("Каждое утро в 9 открыть почту и сказать погоду");
    expect(html).toContain("Когда подключу наушники, включить музыку");
    expect(html).toContain("Когда закончится встреча, напомнить отправить итоги");
    expect(html).not.toMatch(/триггер|услови|действи/i);
  });

  test("list uses lowercase after colon, hides 'missed' on headphones, disables switch on missing app with Choose", () => {
    setLanguage("ru");
    const items: Automation[] = [
      {
        id: "s1",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5, 6, 7] },
        steps: [
          { do: "open_app", app: "outlook" },
          { do: "say", what: "weather" },
        ],
        last: { key: "k1", at: "2026-12-26T09:00:00", result: "done" },
      },
      {
        id: "s2",
        name: "",
        on: true,
        createdAt: "2026-12-20T10:00:00Z",
        trigger: { type: "audio", deviceId: "sony", deviceName: "Sony WH-1000XM5" },
        steps: [{ do: "music_play" }],
        last: { key: "k2", at: "2026-12-26T10:00:00", result: "missed" },
      },
      {
        id: "s3",
        name: "",
        on: true,
        createdAt: "2026-12-20T11:00:00Z",
        trigger: { type: "calendar", edge: "end", offsetMin: 0 },
        steps: [{ do: "remind", text: "Отправить итоги" }],
        last: { key: "k3", at: "2026-12-25T18:00:00", result: "missed" },
      },
      {
        id: "s4",
        name: "",
        on: true,
        createdAt: "2026-12-20T12:00:00Z",
        trigger: { type: "time", at: "10:00", days: [1, 3] },
        steps: [{ do: "open_app", app: "RemovedApp" }],
      },
    ];

    const html = renderToStaticMarkup(
      <SchedulesTab
        initialItems={items}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialCalendarConnected={false}
        now={NOW}
      />,
    );

    // Owner correction #1: lowercase verb after colon, and "Сработало сегодня в 9:00".
    expect(html).toContain("Каждый день в 9:00: открыть Outlook и сказать погоду");
    expect(html).toContain("Сработало сегодня в 9:00");
    expect(html).toContain("По понедельникам и средам в 10:00: открыть RemovedApp");

    // Owner correction #2: "Пропущено: ПК был выключен" appears once (for calendar s3, NOT headphones s2).
    expect(html.split("Пропущено: ПК был выключен")).toHaveLength(2);
    expect(html).toContain("Сейчас не подключены");
    expect(html).toContain("Календарь не подключён");

    // Owner correction #3: missing app disables switch and shows "Выбрать".
    expect(html).toContain("Программа RemovedApp не найдена");
    expect(html).toContain(">Выбрать</button>");
    expect(html).toContain('aria-checked="false" aria-label="По понедельникам и средам в 10:00: открыть RemovedApp" disabled=""');
  });

  test("inline editor renders When, What to do, live phrase preview, inline delete confirm, and no jargon", () => {
    setLanguage("ru");
    const items: Automation[] = [
      {
        id: "s1",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
        steps: [{ do: "volume", level: 35 }],
      },
    ];
    const editHtml = renderToStaticMarkup(
      <SchedulesTab
        initialItems={items}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialEditingId="s1"
        now={NOW}
      />,
    );
    expect(editHtml).toContain("По будням в 9:00: поставить громкость 35\u00a0%");
    expect(editHtml).toContain("Когда");
    expect(editHtml).toContain("Что сделать");
    expect(editHtml).toContain("Проверить сейчас");
    expect(editHtml).toContain("Сохранить");
    expect(editHtml).toContain(">35\u00a0%</span>");
    expect(editHtml).not.toContain("1/5");
    expect(editHtml).not.toContain("Не больше 5 дел");
    expect(editHtml).toContain("Добавить дело");
    expect(editHtml).not.toMatch(/триггер|услови|действи/i);

    const fiveSteps: Automation[] = [
      {
        id: "s5",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
        steps: [
          { do: "open_app", app: "outlook" },
          { do: "mode", modeId: "work" },
          { do: "music_play" },
          { do: "volume", level: 40 },
          { do: "say", what: "weather" },
        ],
      },
    ];
    const fiveHtml = renderToStaticMarkup(
      <SchedulesTab
        initialItems={fiveSteps}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialEditingId="s5"
        now={NOW}
      />,
    );
    expect(fiveHtml).not.toContain("Добавить дело");
    expect(fiveHtml).not.toContain("5/5");
    expect(fiveHtml).toContain("Не больше 5 дел");

    const delHtml = renderToStaticMarkup(
      <SchedulesTab
        initialItems={items}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialEditingId="s1"
        initialConfirmDeleteId="s1"
        now={NOW}
      />,
    );
    expect(delHtml).toContain("Удалить это расписание?");
    expect(delHtml).toContain("btn-danger");
  });

  test("Talk cards show one waiting card at a time without 'Установлено' badge (owner correction #4)", () => {
    setLanguage("ru");
    const confirmHtml = renderToStaticMarkup(
      <ScheduleTalkCards
        card={{
          kind: "confirm",
          id: "c1",
          draft: {
            name: "",
            on: true,
            trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5, 6, 7] },
            steps: [
              { do: "open_app", app: "Outlook" },
              { do: "say", what: "weather" },
            ],
          },
          onTurnOn: vi.fn(),
          onCancel: vi.fn(),
        }}
      />,
    );
    expect(confirmHtml).toContain("Каждый день в 9:00: открыть Outlook и сказать погоду");
    expect(confirmHtml).toContain('class="btn btn-primary"');
    expect(confirmHtml).toContain(">Включить</button>");
    expect(confirmHtml).toContain(">Отмена</button>");
    expect(confirmHtml.split("sched-talk-card")).toHaveLength(2);

    const clarifyHtml = renderToStaticMarkup(
      <ScheduleTalkCards
        card={{
          kind: "clarify",
          id: "c2",
          question: "Какую почту открывать?",
          options: [
            { id: "outlook", label: "Outlook" },
            { id: "thunderbird", label: "Thunderbird" },
          ],
          onPick: vi.fn(),
          onCancel: vi.fn(),
        }}
      />,
    );
    expect(clarifyHtml).toContain("Какую почту открывать?");
    expect(clarifyHtml).toContain("Outlook");
    expect(clarifyHtml).toContain("Thunderbird");
    expect(clarifyHtml).not.toContain("Установлено");
    expect(clarifyHtml.split("sched-talk-card")).toHaveLength(2);
  });

  test("failed step label uses phrase builder when last.step is valid, falls back cleanly otherwise", () => {
    setLanguage("ru");
    const items: Automation[] = [
      {
        id: "f1",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
        steps: [
          { do: "open_app", app: "outlook" },
          { do: "say", what: "weather" },
        ],
        last: { key: "k1", at: "2026-12-26T09:00:00", result: "failed", step: 1 },
      },
      {
        id: "f2",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "10:00", days: [1] },
        steps: [{ do: "music_play" }],
        last: { key: "k2", at: "2026-12-26T10:00:00", result: "failed", step: 9 },
      },
      {
        id: "f3",
        name: "",
        on: true,
        createdAt: "2026-12-20T09:00:00Z",
        trigger: { type: "time", at: "11:00", days: [1] },
        steps: [{ do: "say", what: "brief" }],
        last: { key: "k3", at: "2026-12-26T11:00:00", result: "failed" },
      },
    ];
    const html = renderToStaticMarkup(
      <SchedulesTab initialItems={items} initialApps={APPS} initialModes={MODES} initialAudioDevices={AUDIO} now={NOW} />,
    );
    expect(html).toContain("Не получилось: открыть Outlook");
    expect(html.split(">Не получилось</span>")).toHaveLength(3); // f2 (out-of-range) and f3 (missing)
  });

  test("music_play hint mentions headphones only for audio trigger", () => {
    setLanguage("ru");
    const timeItem: Automation = {
      id: "m1",
      name: "",
      on: true,
      createdAt: "2026-12-20T09:00:00Z",
      trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
      steps: [{ do: "music_play" }],
    };
    const timeHtml = renderToStaticMarkup(
      <SchedulesTab
        initialItems={[timeItem]}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialEditingId="m1"
        now={NOW}
      />,
    );
    expect(timeHtml).toContain("Продолжит, только если плеер уже открыт.");
    expect(timeHtml).not.toContain("эти наушники");

    const audioItem: Automation = {
      ...timeItem,
      id: "m2",
      trigger: { type: "audio", deviceId: "sony", deviceName: "Sony WH-1000XM5" },
    };
    const audioHtml = renderToStaticMarkup(
      <SchedulesTab
        initialItems={[audioItem]}
        initialApps={APPS}
        initialModes={MODES}
        initialAudioDevices={AUDIO}
        initialEditingId="m2"
        now={NOW}
      />,
    );
    expect(audioHtml).toContain("Продолжит, только если плеер уже открыт и выбраны эти наушники.");
  });

  test("memory transport supports get / upsert / runNow / remove", async () => {
    const tr = createMemorySchedulesTransport();
    const created = await tr.upsert({
      name: "",
      on: true,
      trigger: { type: "time", at: "09:00", days: [1, 2, 3, 4, 5] },
      steps: [{ do: "music_play" }],
    });
    expect((await tr.get())).toHaveLength(1);
    const ran = await tr.runNow(created.id);
    expect(ran.last?.result).toBe("done");
    await tr.remove(created.id);
    expect((await tr.get())).toHaveLength(0);
  });
});
