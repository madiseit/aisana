import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage } from "@aisana/shared";
import VoiceSection from "../src/tabs/VoiceSection";
import { resolveSmartState, smartBytesLabel, smartProgressText, type VoiceStatusWithSmart } from "../src/tabs/voiceSmart";
import { revealAnchor } from "../src/ui/searchRegistry";

const BASE: VoiceStatusWithSmart = {
  state: "ready",
  hardware: { ramGb: 32 },
  model: "standard",
  downloadGb: 3.2,
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  mics: ["Microphone (USB)"],
};

describe("T78.14b simple voice settings (§14.19)", () => {
  it("resolves all Smart answers states including active weak PC states", () => {
    expect(resolveSmartState({ ...BASE, smart: { ready: false, leftBytes: 2_600_000_000 } }, "commands")).toBe("none");
    expect(
      resolveSmartState(
        { ...BASE, smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } } },
        "commands",
      ),
    ).toBe("downloading");
    expect(
      resolveSmartState(
        {
          ...BASE,
          smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } },
          smartPaused: true,
        },
        "commands",
      ),
    ).toBe("paused");
    expect(resolveSmartState({ ...BASE, smart: { ready: true, leftBytes: 0 } }, "ai")).toBe("ready_on");
    expect(resolveSmartState({ ...BASE, smart: { ready: true, leftBytes: 0 } }, "commands")).toBe("ready_off");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: false, leftBytes: 2_600_000_000 } }, "commands")).toBe("weak_none");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: true, leftBytes: 0 } }, "ai")).toBe("weak_ready_on");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: true, leftBytes: 0 } }, "commands")).toBe("weak_ready_off");
    expect(resolveSmartState({ ...BASE, smartError: "network" }, "commands")).toBe("error");
  });

  it("renders Essentials card with 6 rows, collapsed shortcut editor, and no technical jargon", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <VoiceSection
        initialStatus={{ ...BASE, mode: "ai", smart: { ready: true, leftBytes: 0 } }}
      />,
    );
    const cardMatch = html.match(/id="voice-essentials"[\s\S]*?<section class="settings-group-card">([\s\S]*?)<\/section>/);
    expect(cardMatch).toBeTruthy();
    const card = cardMatch![1]!;
    expect((card.match(/class="settings-row[\s"]/g) ?? []).length).toBe(6);
    expect(card).toContain("Отзываться на имя «Aisana»");
    expect(card).toContain("Умные ответы");
    expect(card).toContain("Скачано");
    expect(card).toContain("Я говорю на");
    expect(card).toContain("Микрофон");
    expect(card).toContain("Отвечать вслух");
    expect(card).toContain("Сочетание клавиш");
    expect(card).toContain("Ctrl + Alt + Space");
    expect(card).not.toContain("Win+D");
    expect(card).not.toMatch(/Режим|ИИ|STT|Qwen|Whisper/i);
  });

  it("renders all Smart answers states with localized sizes and live weak PC controls", () => {
    setLanguage("ru");
    expect(smartBytesLabel(2_600_000_000)).toBe("2,6 ГБ");
    expect(smartProgressText(1_200_000_000, 2_600_000_000)).toBe("1,2 из 2,6 ГБ");

    const noneHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, mode: "commands", smart: { ready: false, leftBytes: 2_600_000_000 } }} />,
    );
    expect(noneHtml).toContain("Скачать · 2,6 ГБ");

    const dlHtml = renderToStaticMarkup(
      <VoiceSection
        initialStatus={{
          ...BASE,
          mode: "commands",
          smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } },
        }}
      />,
    );
    expect(dlHtml).toContain("1,2 из 2,6 ГБ");
    expect(dlHtml).toContain("Пауза");

    const pausedHtml = renderToStaticMarkup(
      <VoiceSection
        initialStatus={{
          ...BASE,
          mode: "commands",
          smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } },
          smartPaused: true,
        }}
      />,
    );
    expect(pausedHtml).toContain("Продолжить · 1,4 ГБ");

    const offHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, mode: "commands", smart: { ready: true, leftBytes: 0 } }} />,
    );
    expect(offHtml).toContain("Понимает только команды");
    expect(offHtml).toContain("Скачано");

    const weakNoneHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, weakPc: true, mode: "commands", smart: { ready: false, leftBytes: 2_600_000_000 } }} />,
    );
    const weakNoneRow = weakNoneHtml.match(/id="section-voice-smart"[\s\S]*?(?=<div id="section-voice-langs-main")/)?.[0] ?? "";
    expect(weakNoneRow).toContain("На этом ПК будет медленно");
    expect(weakNoneRow).toContain("Скачать · 2,6 ГБ");
    expect(weakNoneRow).not.toContain("btn-primary");
    expect(weakNoneRow).not.toContain("settings-switch");

    const weakReadyHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, weakPc: true, mode: "commands", smart: { ready: true, leftBytes: 0 } }} />,
    );
    const weakReadyRow = weakReadyHtml.match(/id="section-voice-smart"[\s\S]*?(?=<div id="section-voice-langs-main")/)?.[0] ?? "";
    expect(weakReadyRow).toContain("На этом ПК будет медленно");
    expect(weakReadyRow).toContain("settings-switch");
    expect(weakReadyRow).not.toContain("disabled");

    const errHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, mode: "commands", smartError: "Network error" }} />,
    );
    expect(errHtml).toContain("Не удалось скачать");
    expect(errHtml).toContain("Повторить");
  });

  it("renders empty voice screen with after-download copy and collapsed Other options", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<VoiceSection initialStatus={{ ...BASE, state: "off" }} />);
    expect(html).toContain("Включи голос");
    expect(html).toContain("После скачивания скажи: «Aisana, который час»");
    expect(html).toContain("Скачать · 3,2 ГБ");
    expect(html).toContain("Всё работает на этом ПК, без интернета");
    expect(html).toContain("Языки:");
    expect(html).toContain("Другие варианты");
    expect(html).toContain('aria-expanded="false"');
  });

  it("expands collapsed disclosure ancestor when revealAnchor targets a nested row", () => {
    const click = vi.fn();
    const trigger = { click };
    const disclosure = {
      classList: { contains: (c: string) => c === "disclosure" },
      querySelector: (sel: string) => (sel.includes("aria-expanded='false'") ? trigger : null),
      parentElement: null,
    };
    const el = {
      parentElement: disclosure,
      scrollIntoView: vi.fn(),
      classList: { add: vi.fn(), remove: vi.fn() },
    };
    const fakeDoc = {
      getElementById: (id: string) => (id === "section-voice-dictation" ? el : null),
    } as unknown as Document;

    const ok = revealAnchor({ id: "voice-dictation", page: "voice", anchor: "voice-dictation", titleKey: "dict.title" }, fakeDoc);
    expect(ok).toBe(true);
    expect(click).toHaveBeenCalledTimes(1);
    expect(el.scrollIntoView).toHaveBeenCalled();
    expect(el.classList.add).toHaveBeenCalledWith("search-highlight");
  });
});
