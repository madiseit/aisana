import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, TABLES, type VoiceStatus } from "@aisana/shared";
import DictationBlock from "../src/tabs/DictationBlock";
import VoiceSection from "../src/tabs/VoiceSection";

const READY: VoiceStatus = {
  state: "ready",
  hardware: { ramGb: 16 },
  model: "light",
  downloadGb: 0.5,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: ["Microphone"],
  commandsOnly: true,
  mode: "commands",
};

// T54.6 (DATA_MODEL.md 13.1 "Удержание клавиши"): "Hold to talk" for commands and dictation.
describe("T54.6 hold to talk", () => {
  it("shows the hold switch under the hotkey, off by default and on when set", () => {
    setLanguage("ru");
    const off = renderToStaticMarkup(<VoiceSection initialStatus={READY} />);
    const row = (html: string) => html.match(/id="section-voice-hold"[\s\S]*?aria-checked="(true|false)"/)?.[1];
    expect(off).toContain("Удерживать, чтобы говорить");
    expect(off).toContain("Держи Ctrl+Alt+Space, пока говоришь");
    expect(row(off)).toBe("false");
    const on = renderToStaticMarkup(<VoiceSection initialStatus={{ ...READY, hotkeyHold: true }} />);
    expect(row(on)).toBe("true");
  });

  it("offers Hold as the trigger of dictation, with its chord", () => {
    setLanguage("en");
    const html = renderToStaticMarkup(
      <DictationBlock initialSettings={{ trigger: { kind: "hold", keys: ["ctrl", "f9"] }, mode: "clean", dictionary: [] }} />,
    );
    expect(html).toContain("Hold the keys");
    expect(html).toContain("Hold Ctrl+F9 while you speak, let go to finish");
  });

  it("has the strings in all 11 languages", () => {
    for (const [lang, table] of Object.entries(TABLES)) {
      for (const key of ["voice.hotkey_hold", "voice.hotkey_hold_desc", "dict.trigger_hold", "dict.trigger_hold_hint"]) {
        expect((table as Record<string, string>)[key], `${lang} ${key}`).toBeTruthy();
      }
    }
  });
});
