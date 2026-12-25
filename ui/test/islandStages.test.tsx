// T28.3: a command shows its stages on the island: "Heard" -> "Understood" -> "Doing it".
import { renderToString } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import { Island } from "../src";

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

  it("DESIGN §14.17: confirm uses verb+object button and Cancel (no Yes), and download shows one bar", () => {
    const ask = renderToString(
      <Island
        event={{
          mode: "expanded",
          voice: {
            active: true,
            phase: "confirm",
            confirmId: "ab",
            confirm: { text: "Привет!", args: { title: "Отправить Асету?", app: "Telegram", actionLabel: "Отправить Асету" } },
          },
        }}
      />,
    );
    const panel = ask.indexOf("island-panel");
    expect(panel).toBeGreaterThan(-1);
    expect(ask.indexOf("island-confirm-btn")).toBeGreaterThan(panel);
    expect(ask).toContain("Отправить Асету");
    expect(ask).toContain("Telegram");
    expect(ask).toContain("Отмена");
    expect(ask).not.toContain(">Да<");
    expect(ask).not.toContain("island-card");

    const done = renderToString(<Island event={{ mode: "expanded", voice: { active: false, phase: "done", reply: "Готово", confirmId: "ab" } }} />);
    expect(done).not.toContain("island-confirm");

    const loading = renderToString(<Island event={{ mode: "expanded", voice: { active: true, phase: "thinking", download: { pct: 42 } } }} />);
    expect(loading).toContain("42%");
    expect(loading).toContain("width:42%");
    expect((loading.match(/island-progress-track/g) ?? []).length).toBe(1);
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
