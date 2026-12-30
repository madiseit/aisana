import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage, type IslandVoiceState, type VoiceTimer } from "@aisana/shared";
import IslandTimers from "../src/island/IslandTimers";
import Island from "../src/island/Island";
import {
  canShowInlineTimer,
  formatTimerLeft,
  isIslandBusyForTimer,
  isTimerSoon,
  sortTimers,
  timerDoneText,
  timerLabel,
  timerRemainingRatio,
  timerSummary,
} from "../src/island/timerModel";

const NOW = 1_700_000_000_000;

const tTea: VoiceTimer = { id: "t1", label: "Чай", endsAt: NOW + 252_000, totalSec: 300 };
const tPasta: VoiceTimer = { id: "t2", label: "Паста", endsAt: NOW + 510_000, totalSec: 600 };
const tLaundry: VoiceTimer = { id: "t3", label: "Стирка", endsAt: NOW + 3_852_000, totalSec: 5400 };
const tSoon: VoiceTimer = { id: "t4", label: "Чай", endsAt: NOW + 7_000, totalSec: 60 };
const tDone: VoiceTimer = { id: "t5", label: "Чай", endsAt: NOW - 1000, totalSec: 300, done: true };
const tNoLabel: VoiceTimer = { id: "t6", endsAt: NOW + 90_000, totalSec: 90 };

describe("T78.6b timerModel", () => {
  it("formats MM:SS below an hour and H:MM:SS from an hour up", () => {
    expect(formatTimerLeft(tTea.endsAt, NOW)).toBe("04:12");
    expect(formatTimerLeft(tSoon.endsAt, NOW)).toBe("00:07");
    expect(formatTimerLeft(tLaundry.endsAt, NOW)).toBe("1:04:12");
    expect(formatTimerLeft(NOW - 5000, NOW)).toBe("00:00");
  });

  it("flags under 10 seconds as soon and computes progress ratio", () => {
    expect(isTimerSoon(tSoon, NOW)).toBe(true);
    expect(isTimerSoon({ ...tSoon, endsAt: NOW + 10_000 }, NOW)).toBe(false);
    expect(isTimerSoon(tDone, NOW)).toBe(false);
    expect(timerRemainingRatio(tTea, NOW)).toBeCloseTo(252 / 300, 3);
    expect(timerRemainingRatio(tDone, NOW)).toBe(0);
  });

  it("sorts multiple timers by end time and summarises nearest + extra count", () => {
    const ordered = sortTimers([tLaundry, tTea, tPasta]);
    expect(ordered.map((x) => x.id)).toEqual(["t1", "t2", "t3"]);
    const s = timerSummary(ordered, NOW)!;
    expect(s.lead.id).toBe("t1");
    expect(s.extra).toBe(2);
    expect(s.timeText).toBe("04:12");
  });

  it("hides inline timer during questions, choices, confirms, send prompts, and active work", () => {
    const reply: IslandVoiceState = { active: true, phase: "done", reply: "Opened Chrome." };
    expect(canShowInlineTimer(reply)).toBe(true);
    expect(isIslandBusyForTimer(reply)).toBe(false);

    expect(canShowInlineTimer({ active: true, phase: "confirm", confirm: { text: "Send?" } })).toBe(false);
    expect(canShowInlineTimer({ active: true, phase: "done", reply: "To whom?", replyKey: "voice.reply.chat_who" })).toBe(false);
    expect(
      canShowInlineTimer({
        active: true,
        phase: "done",
        reply: "Morning or evening?",
        choices: { ask: "a1", items: [{ text: "Morning" }, { text: "Evening" }] },
      }),
    ).toBe(false);
    expect(canShowInlineTimer({ active: true, phase: "listening" })).toBe(false);
    expect(canShowInlineTimer({ active: true, phase: "done", executing: true, reply: "Running" })).toBe(false);
  });

  it("uses localized fallback label and done text", () => {
    setLanguage("ru");
    expect(timerLabel(tNoLabel)).toBe("Таймер");
    expect(timerDoneText(tDone)).toBe("Таймер «Чай» закончился");
    setLanguage("en");
    expect(timerLabel(tNoLabel)).toBe("Timer");
    expect(timerDoneText(tDone)).toBe("Timer “Чай” is done");
  });
});

describe("T78.6b IslandTimers markup", () => {
  it("renders capsule with dir=ltr on digits and +N count in Arabic", () => {
    setLanguage("ar");
    const html = renderToStaticMarkup(<IslandTimers mode="capsule" timers={[tTea, tPasta, tLaundry]} nowMs={NOW} />);
    expect(html).toContain('dir="ltr">04:12</span>');
    expect(html).toContain('dir="ltr">+2</span>');
    expect(html).not.toContain("orb-arc");
  });

  it("renders expanded rows (up to 4) with +1 min, +5 min, and Cancel buttons", () => {
    setLanguage("en");
    const extra1: VoiceTimer = { id: "t7", label: "Bread", endsAt: NOW + 900_000, totalSec: 900 };
    const extra2: VoiceTimer = { id: "t8", label: "Rice", endsAt: NOW + 1_200_000, totalSec: 1200 };
    const html = renderToStaticMarkup(
      <IslandTimers mode="expanded" timers={[tTea, tPasta, tLaundry, extra1, extra2]} nowMs={NOW} />,
    );
    expect(html).toContain("+1 min");
    expect(html).toContain("+5 min");
    expect(html).toContain("Cancel");
    expect((html.match(/class="island-timer-row"/g) ?? []).length).toBe(4);
    expect(html).not.toContain("Стирка");
  });

  it("renders finished timer with quiet Dismiss and +1 min", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<IslandTimers mode="done" timers={[tDone]} nowMs={NOW} />);
    expect(html).toContain("Таймер «Чай» закончился");
    expect(html).toContain("Закрыть");
    expect(html).toContain("+1 мин");
    expect(html).not.toContain("is-primary");
  });

  it("renders Island capsule and done states from real event.timer field", () => {
    setLanguage("ru");
    const capHtml = renderToStaticMarkup(
      <Island event={{ mode: "expanded", timer: "set" }} timers={[tTea]} timerNowMs={NOW} />,
    );
    expect(capHtml).toContain("is-timer-capsule");
    expect(capHtml).toContain("island-timer-capsule");
    expect(capHtml).toContain("04:12");

    const doneHtml = renderToStaticMarkup(
      <Island event={{ mode: "expanded", timer: "done" }} timers={[tDone]} timerNowMs={NOW} />,
    );
    expect(doneHtml).toContain("is-content");
    expect(doneHtml).toContain("island-timer-done");
    expect(doneHtml).not.toContain("is-primary");
  });

  it("highlights under-10-second timer digits with is-soon class", () => {
    setLanguage("en");
    const html = renderToStaticMarkup(<IslandTimers mode="inline" timers={[tSoon]} nowMs={NOW} />);
    expect(html).toContain("island-timer-inline is-soon");
    expect(html).toContain('dir="ltr">00:07</span>');
  });

  it("renders nothing when timer list is empty", () => {
    expect(renderToStaticMarkup(<IslandTimers mode="capsule" timers={[]} nowMs={NOW} />)).toBe("");
  });
});
