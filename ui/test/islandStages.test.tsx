// T28.3: a command shows its stages on the island: "Heard" -> "Understood" -> "Doing it".
import { renderToString } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { en, setLanguage, tVoice } from "@aisana/shared";
import { CONFIRM_SPECS, Island, resolveConfirmView } from "../src";

describe("the previous line of a song (T28.5b)", () => {
  it("is what the PC says it is: none on a new track or at the first line", () => {
    const song = (title: string, lyrics: { current: string; prev?: string }) =>
      renderToString(<Island event={{ mode: "compact", playing: true, track: { title, artist: "A" }, lyrics: { playing: true, ...lyrics } }} />);
    expect(song("One", { current: "second line", prev: "first line" })).toContain("first line");
    const next = song("Two", { current: "opening line" });
    expect(next).toContain('island-lyric-prev"></div>');
    expect(next).not.toContain("first line");
  });
});

describe("the wait for a follow-up (T43.2)", () => {
  it("keeps the answer on show and draws a line that runs out in that time", () => {
    const waiting = renderToString(<Island event={{ mode: "expanded", voice: { active: true, phase: "listening", reply: "Done answer", followMs: 4000 } }} />);
    expect(waiting).toContain("Done answer");
    expect(waiting).toContain("island-follow-fill");
    expect(waiting).toContain("animation-duration:4000ms");
    const speaking = renderToString(<Island event={{ mode: "expanded", voice: { active: true, phase: "listening" } }} />);
    expect(speaking).not.toContain("island-follow");
  });
});

describe("the stages of a command (T28.3 / DESIGN §14.17)", () => {
  beforeEach(() => setLanguage("ru"));

  it("working state shows the step label once, a single 2 px progress bar, and no Doing word or chips", () => {
    const html = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "thinking",
            heard: "громче",
            understood: { text: "изменить громкость" },
            executing: true,
            slow: { etaSec: 10, elapsedSec: 3 },
            download: { pct: 50 },
            chips: [{ label: "Начать заметку", command: "note_start" }],
          },
        }}
        onStopSlow={() => {}}
      />,
    );
    expect(html).toContain("изменить громкость");
    expect(html).not.toContain("Поняла:");
    expect(html).not.toContain("Выполняю");
    expect(html).not.toContain("Делаю");
    expect(html).not.toContain("Начать заметку");
    // Exactly one progress bar track.
    expect((html.match(/island-progress-track/g) ?? []).length).toBe(1);
    expect(html).toContain("island-work-stop");
  });

  it("T73.20: a send question whose text could not be read says so and keeps both buttons", () => {
    const html = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "confirm",
            confirmId: "ab",
            confirm: { key: "voice.confirm.chat_send_unread", text: "x", args: { place: "Асет · WhatsApp", what: "" } },
          },
        }}
      />,
    );
    expect(html).toContain("Текст сообщения прочитать не удалось");
    expect(html).toContain("Асет · WhatsApp");
    expect(html).toContain("island-confirm-btn is-yes");
    expect(html).toContain("island-confirm-btn is-no");
  });

  it("DESIGN §14.17: chat_send uses key table, never content words/quotes, and download shows one bar", () => {
    const ask = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "confirm",
            confirmId: "ab",
            confirm: {
              key: "voice.confirm.chat_send",
              text: "Асет · WhatsApp · Отправить «Буду через 10 минут»?",
              args: { place: "Асет · WhatsApp", what: "Буду через 10 минут" },
            },
          },
        }}
      />,
    );
    const panel = ask.indexOf("island-panel");
    expect(panel).toBeGreaterThan(-1);
    expect(ask.indexOf("island-confirm-btn")).toBeGreaterThan(panel);
    expect(ask).toContain("Отправить?");
    expect(ask).toContain("Асет · WhatsApp");
    expect(ask).toContain("Буду через 10 минут");
    expect(ask).toContain(">Отправить<");
    expect(ask).toContain(">Отмена<");
    expect(ask).not.toContain(">Да<");
    expect(ask).not.toContain("island-card");
    expect(ask).not.toContain("is-destructive");

    const done = renderToString(<Island event={{ mode: "expanded", voice: { active: false, phase: "done", reply: "Готово", confirmId: "ab" } }} />);
    expect(done).not.toContain("island-confirm");

    const loading = renderToString(<Island event={{ mode: "expanded", voice: { active: true, phase: "thinking", download: { pct: 42 } } }} />);
    expect(loading).toContain("42%");
    expect(loading).toContain("width:42%");
    expect((loading.match(/island-progress-track/g) ?? []).length).toBe(1);
  });

  it("T73.17: covers every voice.confirm.* key in en.ts with exact destructive flags", () => {
    setLanguage("ru");
    const allConfirmKeys = Object.keys(en).filter((k) => k.startsWith("voice.confirm.")).sort();
    expect(allConfirmKeys.length).toBeGreaterThanOrEqual(29);
    const expectedDestructive = new Set([
      "voice.confirm.empty_bin",
      "voice.confirm.list_delete",
      "voice.confirm.close_force",
    ]);
    for (const key of allConfirmKeys) {
      expect(CONFIRM_SPECS, `missing CONFIRM_SPECS entry for ${key}`).toHaveProperty(key);
      const view = resolveConfirmView({
        active: true,
        phase: "confirm",
        confirm: { key, text: "fallback", args: { place: "App", what: "Target", name: "Item", page: "Home", text: "Note", agent: "Claude", minutes: "5" } },
      });
      expect(view.actionLabel.trim().length, `empty button for ${key}`).toBeGreaterThan(0);
      expect(view.destructive, `destructive flag for ${key}`).toBe(expectedDestructive.has(key));
    }
    const unknown = resolveConfirmView({
      active: true,
      phase: "confirm",
      confirm: { key: "voice.confirm.unknown_future", text: "Удалить всё?" },
    });
    expect(unknown.actionLabel).toBe("Подтвердить");
    expect(unknown.destructive).toBe(false);
  });

  it("T73.17: quotes and 'delete' words inside message content never change button label or color", () => {
    setLanguage("ru");
    const evil = '«Удалить все файлы» — delete everything! "Очистить корзину"';
    const html = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "confirm",
            confirmId: "evil",
            confirm: {
              key: "voice.confirm.chat_send",
              text: `${evil}`,
              args: { place: "Асет · WhatsApp", what: evil },
            },
          },
        }}
      />,
    );
    expect(html).toContain(">Отправить?<");
    expect(html).toContain(">Отправить<");
    expect(html).toContain(evil.replaceAll('"', "&quot;"));
    expect(html).not.toContain("is-destructive");
    expect(html).not.toContain(">Удалить<");
  });

  it("T73.17: long chat_send message renders full body without changing button", () => {
    setLanguage("ru");
    const longMsg = "Привет! ".repeat(40).trim();
    const html = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "confirm",
            confirmId: "long",
            confirm: { key: "voice.confirm.chat_send", text: longMsg, args: { place: "Асет · WhatsApp", what: longMsg } },
          },
        }}
      />,
    );
    expect(html).toContain(longMsg);
    expect(html).toContain(">Отправить<");
    expect(html).toContain("island-confirm-body");
  });

  it("T73.17: chat_which renders 4 plain non-clickable names, chat_who/chat_what show hint, task_paused shows Resume/Stop", () => {
    setLanguage("ru");
    const names = "Асет Нургалиев, Асет (работа), Асет и Дана, Асет Ибраев";
    const whichHtml = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: { active: false, phase: "done", replyKey: "voice.reply.chat_which", replyArgs: { name: names }, reply: tVoice("voice.reply.chat_which", { name: names }, undefined) },
        }}
      />,
    );
    expect(whichHtml).toContain("Кому?");
    expect((whichHtml.match(/island-choice-text/g) ?? []).length).toBe(4);
    expect(whichHtml).toContain("Асет Нургалиев");
    expect(whichHtml).toContain("Асет Ибраев");
    expect(whichHtml).not.toContain("<button");
    expect(whichHtml).not.toContain("island-choice-row");

    const whoHtml = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: { active: false, phase: "done", replyKey: "voice.reply.chat_who", reply: tVoice("voice.reply.chat_who", undefined, undefined) },
        }}
      />,
    );
    expect(whoHtml).toContain("Кому?");
    expect(whoHtml).toContain("Например: открой чат с Асетом");
    expect(whoHtml).toContain("island-hint-text");

    const whatHtml = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: { active: false, phase: "done", replyKey: "voice.reply.chat_what", reply: tVoice("voice.reply.chat_what", undefined, undefined) },
        }}
      />,
    );
    expect(whatHtml).toContain("Что написать?");
    expect(whatHtml).toContain("Например: скажи, что буду в пять");

    const pausedHtml = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: { active: false, phase: "done", replyKey: "voice.reply.task_paused", reply: tVoice("voice.reply.task_paused", undefined, undefined) },
        }}
        onConfirm={() => {}}
        onStopSlow={() => {}}
      />,
    );
    expect(pausedHtml).toContain("Мышь у тебя, я жду");
    expect(pausedHtml).toContain(">Продолжить<");
    expect(pausedHtml).toContain(">Стоп<");
    expect(pausedHtml).not.toContain("is-capsule");
  });

  it("a phrase that is not a command yet is shown as it was heard", () => {
    const html = renderToString(<Island event={{ mode: "expanded", voice: { active: true, phase: "thinking", heard: "что на экране" } }} />);
    expect(html).toContain("что на экране");
    expect(html).not.toContain("Услышал");
    expect(html).not.toContain("Выполняю");
  });
});

describe("the part that is being read (T53.6)", () => {
  it("takes the place of the answer while it sounds; a short answer or silence leaves the answer as it is", () => {
    const reply = "The first sentence of a long answer. The second sentence of it.";
    const island = (speakingPart?: string) => renderToString(<Island event={{ mode: "expanded", voice: { active: false, phase: "done", reply, speakingPart } }} />);
    const reading = island("The second sentence of it.");
    expect(reading).toContain('class="island-spoken">The second sentence of it.<');
    expect(reading).not.toContain("The first sentence");
    expect(island().replace(/<[^>]+>/g, "")).toContain(reply);
    expect(island()).not.toContain("island-spoken");
  });
});
