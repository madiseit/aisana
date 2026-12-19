import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage, type FaceState } from "@aisana/shared";
import Screensaver from "../src/display/Screensaver";
import { resetState, setState } from "../src/store/store";
import VoiceScreen, { ringStateFromVoice } from "../src/voice/VoiceScreen";

describe("T48.5 / T48.4 Phone VoiceScreen & Screensaver with RingFace", () => {
  it("drives RingFace from authoritative M48 FaceInfo across all 10 states", () => {
    setLanguage("ru");
    const states: FaceState[] = ["idle", "listen", "think", "speak", "happy", "ask", "error", "work", "muted", "sleep"];
    for (const s of states) {
      const res = ringStateFromVoice(null, {
        recording: false,
        face: {
          state: s,
          level: s === "listen" || s === "speak" ? 0.55 : undefined,
          progress: s === "work" ? 0.42 : undefined,
        },
      });
      expect(res.ringState).toBe(s);
      if (s === "work") expect(res.caption).toContain("42%");
      if (s === "listen" || s === "speak") expect(res.level).toBe(0.55);
    }
    setLanguage("en");
  });

  it("maps VoiceInfo fallback phases when FaceInfo is absent", () => {
    setLanguage("ru");
    expect(ringStateFromVoice(null, { recording: false })).toEqual({
      ringState: "idle",
      caption: "Скажи «Aisana»",
      isListening: false,
      isConfirm: false,
    });
    expect(ringStateFromVoice({ state: "listening", heard: "Привет" }, { recording: true, localLevel: 0.4 })).toEqual({
      ringState: "listen",
      level: 0.4,
      caption: "Привет",
      isListening: true,
      isConfirm: false,
    });
    expect(ringStateFromVoice({ state: "thinking", heard: "Погода?" }, { recording: false })).toEqual({
      ringState: "think",
      caption: "Думаю…",
      heard: "Погода?",
      isListening: false,
      isConfirm: false,
    });
    expect(
      ringStateFromVoice({ state: "confirm", confirm: { text: "Открыть Spotify?" } }, { recording: false }),
    ).toEqual({
      ringState: "ask",
      caption: "Открыть Spotify?",
      heard: undefined,
      isListening: false,
      isConfirm: true,
    });
    expect(ringStateFromVoice({ state: "done", reply: "Включаю музыку" }, { recording: false })).toEqual({
      ringState: "happy",
      caption: "Включаю музыку",
      heard: undefined,
      isListening: false,
      isConfirm: false,
    });
    expect(ringStateFromVoice({ state: "error" }, { recording: false })).toEqual({
      ringState: "error",
      caption: "Не получилось",
      heard: undefined,
      isListening: false,
      isConfirm: false,
    });
    setLanguage("en");
  });

  it("renders full-screen RingFace in VoiceScreen & Screensaver driven by state.face", () => {
    setLanguage("en");
    const listenHtml = renderToStaticMarkup(
      <VoiceScreen
        voice={{ state: "listening" }}
        face={{ state: "speak", level: 0.7 }}
        recording={false}
        level={0}
        onStop={() => {}}
        onClose={() => {}}
      />,
    );
    expect(listenHtml).toContain("voice-screen");
    expect(listenHtml).toContain('data-ring-state="speak"');
    expect(listenHtml).toContain('data-ring-variant="phone"');
    expect(listenHtml).toContain('aria-label="Close"');

    const askHtml = renderToStaticMarkup(
      <VoiceScreen
        voice={{ state: "confirm", confirm: { text: "Open Spotify?" } }}
        face={{ state: "ask" }}
        recording={false}
        level={0}
        onStop={() => {}}
        onClose={() => {}}
      />,
    );
    expect(askHtml).toContain('data-ring-state="ask"');
    expect(askHtml).toContain("Open Spotify?");
    expect(askHtml).toContain("Yes");
    expect(askHtml).toContain("No");

    resetState();
    setState({
      conn: "online",
      state: {
        layout: {
          grid: { cols: 4, rows: 3 },
          display: {
            theme: "amoled",
            language: "ru",
            dimAfterSec: 60,
            dimLevel: 0.3,
            sleepAfterSec: 600,
            pixelShift: true,
            night: { enabled: false, from: "23:00", to: "07:00" },
          },
          pages: [],
        },
        sys: null,
        statuses: [],
        notifications: [],
        vars: {},
        focus: null,
        media: null,
        icons: {},
        face: { state: "work", progress: 0.65 },
      },
    });
    setLanguage("ru");
    const saverHtml = renderToStaticMarkup(<Screensaver />);
    expect(saverHtml).toContain('data-ring-state="work"');
    expect(saverHtml).toContain("Выполняю… 65%");

    // T48.R: no "Sleeping" caption on the screensaver, the face alone shows sleep.
    setState((s) => ({ state: { ...s.state!, face: { state: "sleep" } } }));
    const sleepHtml = renderToStaticMarkup(<Screensaver />);
    expect(sleepHtml).toContain('data-ring-state="sleep"');
    expect(sleepHtml).not.toContain("ring-face-caption");
    expect(sleepHtml).not.toContain(">Спит<"); // only the screen-reader label keeps the word
    resetState();
    setLanguage("en");
  });
});
