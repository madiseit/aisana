import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, TABLES, type VoiceStatus, type WakeStatus } from "@aisana/shared";
import VoiceCheckPanel, { stepLine } from "../src/tabs/VoiceCheckPanel";
import VoiceSection, { formatHardware } from "../src/tabs/VoiceSection";
import WakeWordBlock, { wakeStateText } from "../src/tabs/WakeWordBlock";

const WEAK_READY: VoiceStatus = {
  state: "ready",
  hardware: { gpu: "Intel UHD Graphics 630", ramGb: 8.0 },
  model: "light",
  downloadGb: 0.5,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  smart: { ready: false, leftBytes: 0 }, mics: ["Microphone"],
  weakPc: true,
  smartAnswers: false,
  commandsOnly: true,
};

const BASE_WAKE: WakeStatus = {
  enabled: true,
  sensitivity: "medium",
  installed: true,
  state: "listening",
  reason: null,
  percent: null,
  heard: 0,
  testing: false,
  size: 36_880_000,
  silent: false,
};

describe("M49 T49.3 UI: commands only, smart answers, quiet & silent mic", () => {
  it("formats commands-only hardware label in ru and en without 'model' word", () => {
    setLanguage("ru");
    expect(formatHardware({ gpu: "Intel UHD Graphics 630", ramGb: 8.0 }, "light", true)).toBe(
      "Этот ПК: Intel UHD Graphics 630, 8,0 ГБ RAM — только команды (быстрее)",
    );
    setLanguage("en");
    expect(formatHardware({ gpu: "Intel UHD Graphics 630", ramGb: 8.0 }, "light", true)).toBe(
      "This PC: Intel UHD Graphics 630, 8.0 GB RAM — commands only (faster)",
    );
  });

  // T54.1: "Voice → Mode" replaces the switch of M49 and is shown on any PC, also before the download.
  it("shows the mode on a weak and on a strong PC, with the mode in force chosen", () => {
    setLanguage("ru");
    const active = (html: string) => html.match(/<div id="section-voice-mode"[\s\S]*?aria-checked="true" class="segmented-item active">([^<]+)</)?.[1];
    const weakHtml = renderToStaticMarkup(<VoiceSection initialStatus={WEAK_READY} openAdvanced />);
    expect(weakHtml).toContain("— только команды (быстрее)");
    expect(active(weakHtml)).toBe("Только команды");
    expect(weakHtml).toContain("Умные ответы");
    expect(weakHtml).toContain("На этом ПК будет медленно");

    const weakOffHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...WEAK_READY, state: "off" }} openAdvanced />,
    );
    expect(weakOffHtml).toContain("— только команды (быстрее)");
    expect(active(weakOffHtml)).toBe("Только команды");

    const strongHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...WEAK_READY, hardware: { ramGb: 32 }, model: "standard", weakPc: false, commandsOnly: false, smartAnswers: true, mode: "ai" }} openAdvanced />,
    );
    expect(active(strongHtml)).toBe("Умный (ИИ)");
  });

  it("shows quiet microphone hint and 'Open sound settings' button, and translates ok commands-only model step", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <VoiceCheckPanel
        initialSteps={[
          { id: "mic", state: "ok", durationMs: 1200, quiet: true, detail: "Microphone is too quiet — raise its level in Windows" },
          { id: "stt", state: "ok", durationMs: 800, detail: "который час" },
          { id: "model", state: "ok", durationMs: 4, errorKey: "voice.reply.commands_only", detail: "On this PC Aisana understands commands only" },
          { id: "action", state: "ok", durationMs: 5, detail: "Open" },
        ]}
      />,
    );
    expect(html).toContain("Микрофон слишком тихий — подними уровень в Windows");
    expect(html).toContain("Открыть настройки звука");
    expect(html).toContain("На этом ПК Aisana понимает только команды");

    expect(
      stepLine({ id: "mic", state: "ok", quiet: true, detail: "raw" }),
    ).toBe("Микрофон слишком тихий — подними уровень в Windows");
  });

  it("shows silent microphone status when WakeStatus.micSilent is true", () => {
    setLanguage("ru");
    const silentStatus: WakeStatus = { ...BASE_WAKE, silent: true, micSilent: true };
    expect(wakeStateText(silentStatus)).toContain("Микрофон молчит");
    const html = renderToStaticMarkup(<WakeWordBlock initialStatus={silentStatus} />);
    expect(html).toContain("Микрофон молчит");
  });

  it("has all M49 strings translated in all 11 i18n dictionaries", () => {
    const langs = Object.entries(TABLES);
    expect(langs).toHaveLength(11);
    for (const [lang, dict] of langs) {
      for (const key of [
        "voice.reply.commands_only",
        "voice.check.mic_too_quiet",
        "voice.status.mic_silent",
        "voice.hw_summary_commands_only",
        "voice.smart_answers",
        "voice.smart_answers_desc",
        "voice.check.open_sound_settings",
      ]) {
        expect(dict[key], `${lang} missing ${key}`).toBeTruthy();
      }
    }
  });
});
