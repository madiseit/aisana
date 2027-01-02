import { createElement } from "react";
import { renderToString } from "react-dom/server";
import { describe, expect, test } from "vitest";
import { readFileSync } from "node:fs";
import { setLanguage, t, type Language, type VoiceStatus } from "@aisana/shared";
import FirstRun, { WIZARD_KEY, markWizardDone, wizardDone } from "../src/tabs/FirstRun";
import TalkTab, {
  SMART_NUDGE_KEY,
  dismissSmartNudge,
  noModelPhrases,
  shouldShowSmartNudge,
  smartNudgeDismissed,
} from "../src/tabs/TalkTab";
import VoiceDownloadBar, { classifyVoiceDownloadError } from "../src/ui/VoiceDownloadBar";
import { resolveTarget } from "../src/App";

const mockVoice: VoiceStatus = {
  state: "off",
  hardware: { gpu: "RTX 3060", vramGb: 12, ramGb: 16 },
  model: "standard",
  downloadGb: 3.2,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  smart: { ready: false, leftBytes: 0 },
  mics: [],
};

function memoryStorage() {
  const map = new Map<string, string>();
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => {
      map.set(k, v);
    },
  };
}

describe("T80.17 first-run single screen, download bar, no-model phrases & smart nudge", () => {
  test("item 1 & 6: FirstRun renders one screen for any startStep and keeps WIZARD_KEY", () => {
    setLanguage("ru");
    expect(WIZARD_KEY).toBe("decka.wizard.done.v1");
    const store = memoryStorage();
    expect(wizardDone(store)).toBe(false);
    markWizardDone(store);
    expect(wizardDone(store)).toBe(true);

    for (const step of [0, 1, 2, 3]) {
      const html = renderToString(
        createElement(FirstRun, { onClose: () => {}, startStep: step, initialVoiceStatus: mockVoice }),
      );
      expect(html).toContain("Привет, я Aisana");
      expect(html).toContain("Скачать голос · 3,2 ГБ");
      expect(html).toContain("Позже");
      expect(html).toContain("Другие варианты");
      expect(html).not.toContain("wizard-steps-bar");
      expect(html).not.toContain("Подключить первый телефон");
    }
  });

  test("item 2: VoiceDownloadBar renders downloading, paused, network error, space error, generic error, and ready", () => {
    setLanguage("ru");
    const dl = renderToString(
      createElement(VoiceDownloadBar, {
        voice: { ...mockVoice, state: "downloading", progress: { done: 1.0e9, total: 3.2e9 } },
        onDownload: () => {},
        onPause: () => {},
      }),
    );
    expect(dl).toContain("1,0 из 3,2 ГБ");
    expect(dl).toContain("Пауза");

    const paused = renderToString(
      createElement(VoiceDownloadBar, {
        voice: { ...mockVoice, state: "off", remainingBytes: 2.1e9 },
        onDownload: () => {},
        onPause: () => {},
      }),
    );
    expect(paused).toContain("Загрузка на паузе");
    expect(paused).toContain("Продолжить");

    const net = classifyVoiceDownloadError({ error: "Network error: failed to connect" });
    expect(net.kind).toBe("network");
    expect(net.text).toBe(t("talk.voice_err_network"));

    const space = classifyVoiceDownloadError({ error: "Disk error: Not enough space on the disk (os error 112)" });
    expect(space.kind).toBe("space");
    expect(space.text).toBe(t("talk.voice_err_space"));

    const generic = classifyVoiceDownloadError({ error: "HTTP 500 unexpected server reply" });
    expect(generic.kind).toBe("other");
    expect(generic.text).toBe("HTTP 500 unexpected server reply");

    const hiddenReady = renderToString(
      createElement(VoiceDownloadBar, {
        voice: { ...mockVoice, state: "ready" },
        showReady: false,
        onDownload: () => {},
        onPause: () => {},
      }),
    );
    expect(hiddenReady).toBe("");

    const shownReady = renderToString(
      createElement(VoiceDownloadBar, {
        voice: { ...mockVoice, state: "ready" },
        showReady: true,
        onDownload: () => {},
        onPause: () => {},
        onDismissReady: () => {},
      }),
    );
    expect(shownReady).toContain("Голос готов");
  });

  test("item 3: all 3 no-model phrases match shared/voice/*.json intents with needs_model() == false across all 11 languages", () => {
    const langs: Language[] = ["ru", "en", "kk", "de", "es", "fr", "pt", "ar", "hi", "ja", "zh"];
    const needsModelTools = new Set(["ask", "screen_ask", "text_transform", "screen_task"]);
    for (const lang of langs) {
      setLanguage(lang);
      const phrases = noModelPhrases();
      expect(phrases).toHaveLength(3);
      const table = JSON.parse(readFileSync(new URL(`../../shared/voice/${lang}.json`, import.meta.url), "utf8")) as {
        verbs?: Record<string, string[]>;
        intents: { tool: string; args?: Record<string, unknown>; patterns?: string[] }[];
      };
      const expand = (pat: string) =>
        pat.replace(/\{v:([^}]+)\}/g, (_, k: string) => table.verbs?.[k]?.[0] ?? "");
      for (const phrase of phrases) {
        const norm = phrase.trim().toLowerCase();
        const match = table.intents.find(
          (i) =>
            !needsModelTools.has(i.tool) &&
            (i.patterns ?? []).some((p) => expand(p).trim().toLowerCase() === norm),
        );
        expect(match, `${lang}: phrase "${phrase}" must match a no-model intent`).toBeDefined();
      }
    }
  });

  test("item 3 & 4: TalkTab shows the 3 no-model phrases when voice is off and Connect phone is secondary", () => {
    setLanguage("ru");
    const html = renderToString(
      createElement(TalkTab, {
        initialStatus: { running: true, clients: [], version: "1.0.0", port: 9247, ip: "192.168.1.20" } as never,
        initialVoice: mockVoice,
        initialCards: [],
        initialSmartMode: { use: "off", consent: false, chatgpt: "signed_out", claude: "missing", model: "", effort: "medium" },
      }),
    );
    expect(html).toContain("Который час");
    expect(html).toContain("Открой калькулятор");
    expect(html).toContain("Сделай громче");
    expect(html).not.toContain("Переведи выделенный текст");
    expect(html).toContain("btn btn-secondary");
    expect(html).toContain("Подключить первый телефон");
    expect(html).not.toContain("talk-btn-primary");
  });

  test("item 5: smart mode nudge shows once after first completed request while off, and routes to assistant:smart", () => {
    const store = memoryStorage();
    expect(SMART_NUDGE_KEY).toBe("aisana.smart.nudge.dismissed.v1");
    expect(smartNudgeDismissed(store)).toBe(false);
    expect(shouldShowSmartNudge([], { use: "off" }, false)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "failed" }], { use: "off" }, false)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "done" }], { use: "chatgpt" }, false)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "done" }], { use: "claude" }, false)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "done" }], null, false)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "done" }], { use: "off" }, true)).toBe(false);
    expect(shouldShowSmartNudge([{ state: "done" }], { use: "off" }, false)).toBe(true);
    dismissSmartNudge(store);
    expect(smartNudgeDismissed(store)).toBe(true);

    expect(resolveTarget("assistant:smart")).toEqual({ tab: "assistant", scrollTo: "smart" });
    expect(resolveTarget("assistant")).toEqual({ tab: "assistant" });
  });
});
