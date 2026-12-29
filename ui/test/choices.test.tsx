import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage, type IslandEvent } from "@aisana/shared";
import Island, { isShortCapsuleEvent } from "../src/island/Island";
import ChoiceOptions from "../src/island/ChoiceOptions";
import TrayMiniPanel from "../src/tray/TrayMiniPanel";
import {
  fitsActionCapsule,
  isPartialRestKey,
  isShortChoicePair,
  nextChoiceIndex,
  validChoices,
} from "../src/island/choiceModel";

describe("T76.7 choiceModel", () => {
  it("accepts only 2..5 items with an ask token", () => {
    expect(validChoices(undefined)).toBeNull();
    expect(validChoices({ ask: "a1", items: [{ text: "One" }] })).toBeNull();
    expect(validChoices({ ask: "", items: [{ text: "A" }, { text: "B" }] })).toBeNull();
    expect(
      validChoices({
        ask: "a1",
        items: [{ text: "1" }, { text: "2" }, { text: "3" }, { text: "4" }, { text: "5" }, { text: "6" }],
      }),
    ).toBeNull();
    expect(validChoices({ ask: "a1", items: [{ text: "A" }, { text: "B" }] })?.items).toHaveLength(2);
    expect(
      validChoices({
        ask: "a1",
        items: [{ text: "1" }, { text: "2" }, { text: "3" }, { text: "4" }, { text: "5" }],
      })?.items,
    ).toHaveLength(5);
  });

  it("detects short pairs (e.g. Morning / Evening) without program notes", () => {
    expect(isShortChoicePair({ ask: "a1", items: [{ text: "Утра" }, { text: "Вечера" }] })).toBe(true);
    expect(isShortChoicePair({ ask: "a1", items: [{ text: "Утра", note: "App" }, { text: "Вечера" }] })).toBe(false);
    expect(isShortChoicePair({ ask: "a1", items: [{ text: "A" }, { text: "B" }, { text: "C" }] })).toBe(false);
  });

  it("navigates list and short pair with arrows including RTL", () => {
    expect(nextChoiceIndex(0, "ArrowDown", 3, false, false)).toBe(1);
    expect(nextChoiceIndex(0, "ArrowUp", 3, false, false)).toBe(2);
    expect(nextChoiceIndex(0, "ArrowRight", 2, true, false)).toBe(1);
    expect(nextChoiceIndex(0, "ArrowRight", 2, true, true)).toBe(1);
    expect(nextChoiceIndex(1, "ArrowLeft", 2, true, false)).toBe(0);
    expect(nextChoiceIndex(0, "Enter", 2, true, false)).toBeNull();
  });

  it("recognizes partial-rest keys and capsule width guard", () => {
    expect(isPartialRestKey("voice.reply.rest_lost_open")).toBe(true);
    expect(isPartialRestKey("voice.reply.rest_lost")).toBe(true);
    expect(isPartialRestKey("voice.reply.done")).toBe(false);
    expect(fitsActionCapsule("Мышь у тебя, я жду", 42)).toBe(true);
    expect(fitsActionCapsule("Very long text\nwith newline", 42)).toBe(false);
  });
});

describe("T76.7 Island, ChoiceOptions & TrayMiniPanel", () => {
  it("renders list choices without numbers and shows 'Say it or tap' hint", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <Island
        theme="dark"
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "done",
            confirmId: "c1",
            replyKey: "voice.reply.chat_which",
            reply: "Кому?",
            choices: {
              ask: "ask-1",
              items: [
                { text: "Дана Исмагулова", note: "WhatsApp" },
                { text: "Данияр Сериков", note: "Telegram" },
                { text: "Рабочий чат проекта", note: "Discord" },
              ],
            },
          },
        }}
      />,
    );
    expect(html).toContain("Дана Исмагулова");
    expect(html).toContain("WhatsApp");
    expect(html).toContain("Telegram");
    expect(html).toContain("Скажи или нажми");
    expect(html).toContain("choice-option-btn is-row");
    expect(html).not.toContain("1.");
  });

  it("renders two equal buttons for short pair choices", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <ChoiceOptions
        choices={{
          ask: "ask-2",
          items: [{ text: "Утра" }, { text: "Вечера" }],
        }}
        onChoose={() => {}}
      />,
    );
    expect(html).toContain("is-pair");
    expect(html).toContain("Утра");
    expect(html).toContain("Вечера");
    expect(html).toContain("Скажи или нажми");
  });

  it("renders Variant A single-line capsule for task_paused and rest_lost_open", () => {
    setLanguage("ru");
    const pausedEv: IslandEvent = {
      mode: "expanded",
      voice: {
        active: true,
        phase: "done",
        confirmId: "p1",
        replyKey: "voice.reply.task_paused",
        reply: "Мышь у тебя, я жду",
      },
    };
    expect(isShortCapsuleEvent(pausedEv)).toBe(true);
    const pausedHtml = renderToStaticMarkup(<Island theme="dark" event={pausedEv} />);
    expect(pausedHtml).toContain("is-capsule");
    expect(pausedHtml).toContain("Продолжить");
    expect(pausedHtml).toContain("Стоп");

    const partialEv: IslandEvent = {
      mode: "expanded",
      voice: {
        active: true,
        phase: "done",
        replyKey: "voice.reply.rest_lost_open",
        reply: "Открыла Блокнот. Остальное не поняла",
      },
    };
    expect(isShortCapsuleEvent(partialEv)).toBe(true);
    const partialHtml = renderToStaticMarkup(<Island theme="dark" event={partialEv} />);
    expect(partialHtml).toContain("is-capsule");
    expect(partialHtml).toContain("Ещё раз");
  });

  it("keeps expanded fallback when paused text is too long for one line", () => {
    setLanguage("ru");
    const longEv: IslandEvent = {
      mode: "expanded",
      voice: {
        active: true,
        phase: "done",
        confirmId: "p2",
        replyKey: "voice.reply.task_paused",
        reply: "Мышь у тебя, я жду — нажми продолжить когда освободишься, пожалуйста",
      },
    };
    expect(isShortCapsuleEvent(longEv)).toBe(false);
    const html = renderToStaticMarkup(<Island theme="dark" event={longEv} />);
    expect(html).toContain("is-content");
    expect(html).toContain("Продолжить");
  });

  it("keeps existing rendering untouched when choices is absent", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <Island
        theme="dark"
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "done",
            replyKey: "voice.reply.chat_which",
            reply: "Кому?\nДана, Данияр",
          },
        }}
      />,
    );
    expect(html).toContain("island-choice-list");
    expect(html).not.toContain("choice-options");
  });

  it("renders compact choices inside TrayMiniPanel", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <TrayMiniPanel
        theme="dark"
        favorites={[]}
        replyMode="choice"
        replyText="Кому?"
        choices={{
          ask: "t1",
          items: [
            { text: "Дана", note: "WhatsApp" },
            { text: "Данияр", note: "Telegram" },
          ],
        }}
      />,
    );
    expect(html).toContain("is-choice");
    expect(html).toContain("Дана");
    expect(html).toContain("WhatsApp");
  });
});
