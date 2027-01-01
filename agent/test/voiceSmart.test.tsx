import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage, type VoiceStatus } from "@aisana/shared";
import VoiceSection, { hotkeyTaken, needsSmartDownload } from "../src/tabs/VoiceSection";
import VoiceCheckPanel from "../src/tabs/VoiceCheckPanel";
import { resolveSmartState, smartBytesLabel, smartErrorFrom, smartProgressText } from "../src/tabs/voiceSmart";
import { revealAnchor, searchRegistry } from "../src/ui/searchRegistry";

const BASE: VoiceStatus = {
  state: "ready",
  hardware: { ramGb: 32 },
  model: "standard",
  downloadGb: 3.2,
  smart: { ready: false, leftBytes: 2_600_000_000 },
  hotkey: ["ctrl", "alt", "space"],
  keepLoaded: false,
  unloadAfterMin: 10,
  speak: false,
  speechPercent: 105,
  phoneButton: true,
  mics: ["Microphone (USB)"],
};

describe("T78.14b simple voice settings (§14.19) with real VoiceStatus.smart", () => {
  it("resolves all Smart answers states and hides raw not_downloaded", () => {
    expect(smartErrorFrom("not_downloaded")).toBeNull();
    expect(smartErrorFrom("network timeout")).toBe("network timeout");

    expect(resolveSmartState({ ...BASE, error: "not_downloaded" }, "commands")).toBe("none");
    expect(
      resolveSmartState(
        { ...BASE, smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } } },
        "commands",
      ),
    ).toBe("downloading");
    expect(
      resolveSmartState(
        { ...BASE, smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } } },
        "commands",
        null,
        true,
      ),
    ).toBe("paused");
    expect(resolveSmartState({ ...BASE, smart: { ready: true, leftBytes: 0 } }, "ai")).toBe("ready_on");
    expect(resolveSmartState({ ...BASE, smart: { ready: true, leftBytes: 0 } }, "commands")).toBe("ready_off");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: false, leftBytes: 2_600_000_000 } }, "commands")).toBe("weak_none");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: true, leftBytes: 0 } }, "ai")).toBe("weak_ready_on");
    expect(resolveSmartState({ ...BASE, weakPc: true, smart: { ready: true, leftBytes: 0 } }, "commands")).toBe("weak_ready_off");
    expect(resolveSmartState({ ...BASE, error: "network" }, "commands")).toBe("error");
  });

  it("T80.8: keeps both a taken shortcut and another trouble", () => {
    const error = "disk is full; The hotkey Ctrl+Alt+Space is used by another program";
    expect(hotkeyTaken({ error })).toBe(true);
    expect(smartErrorFrom(error)).toBe("disk is full");
  });

  it("does not take a taken hotkey for a failed download", () => {
    const error = "The hotkey Ctrl+Alt+Space is used by another program";
    const half = { done: 1_200_000_000, total: 2_600_000_000 };
    expect(resolveSmartState({ ...BASE, error }, "commands")).toBe("none");
    expect(resolveSmartState({ ...BASE, error, smart: { ready: false, leftBytes: 1_400_000_000, progress: half } }, "commands")).toBe("downloading");
    expect(resolveSmartState({ ...BASE, error, smart: { ready: false, leftBytes: 1_400_000_000, paused: true } }, "commands")).toBe("paused");
    expect(resolveSmartState({ ...BASE, error: "network timeout" }, "commands")).toBe("error");
  });

  it("T78.20: says Continue when the PC says the download is begun, also after a restart", () => {
    setLanguage("ru");
    const smart = (leftBytes: number, paused?: boolean): VoiceStatus => ({ ...BASE, mode: "commands", smart: { ready: false, leftBytes, paused } });
    // The light model is smaller than the default one: the size alone says nothing.
    expect(resolveSmartState(smart(1_320_000_000), "commands")).toBe("none");
    expect(resolveSmartState(smart(1_320_000_000, true), "commands")).toBe("paused");
    expect(resolveSmartState({ ...smart(2_600_000_000, true), weakPc: true }, "commands")).toBe("paused");
    expect(renderToStaticMarkup(<VoiceSection initialStatus={smart(2_700_000_000, true)} />)).toContain("Продолжить · 2,7 ГБ");
    // Everything is downloaded and only the check is left: no size.
    const all = renderToStaticMarkup(<VoiceSection initialStatus={smart(0, true)} />);
    expect(all).toContain(">Продолжить<");
    expect(all).not.toContain("Скачать · ");
  });

  it("T78.17: asks to download before Smart, and says a taken shortcut calmly under it", () => {
    setLanguage("ru");
    expect(needsSmartDownload("not_downloaded")).toBe(true);
    expect(needsSmartDownload("network timeout")).toBe(false);
    const off = renderToStaticMarkup(
      <VoiceSection openAdvanced initialNeedsSmart initialStatus={{ ...BASE, state: "off", mode: "commands" }} />,
    );
    expect(off).toContain("Сначала скачай умные ответы");
    expect(off).toContain(">Скачать<");
    expect(off).not.toContain("not_downloaded");

    const taken = { ...BASE, error: "The hotkey Ctrl+Alt+Space is used by another program" };
    expect(hotkeyTaken(taken)).toBe(true);
    expect(hotkeyTaken({ error: "network timeout" })).toBe(false);
    const html = renderToStaticMarkup(<VoiceSection initialStatus={taken} />);
    expect(html).toContain("Сочетание занято другой программой. Выбери другое.");
    expect(html).not.toContain("used by another program");
    expect(html).not.toContain("banner-error");
  });

  it("renders Essentials card with 6 rows, collapsed shortcut editor, and no duplicates in sections", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(
      <VoiceSection
        openAllSections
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

    // No language grid inside Recognition, no Mode row inside Models, short Remove button
    const sttBlock = html.match(/id="voice-sec-stt"[\s\S]*?id="voice-sec-reply"/)?.[0] ?? "";
    expect(sttBlock).not.toContain("speech-langs-grid");
    const modelsBlock = html.match(/id="voice-sec-models"[\s\S]*?id="voice-help"/)?.[0] ?? "";
    expect(modelsBlock).not.toContain('id="section-voice-mode"');
    expect(modelsBlock).toContain("Удалить…");
  });

  it("renders all Smart answers states with localized sizes and never exposes not_downloaded", () => {
    setLanguage("ru");
    expect(smartBytesLabel(2_600_000_000)).toBe("2,6 ГБ");
    expect(smartProgressText(1_200_000_000, 2_600_000_000)).toBe("1,2 из 2,6 ГБ");

    const noneHtml = renderToStaticMarkup(
      <VoiceSection initialStatus={{ ...BASE, mode: "commands", error: "not_downloaded" }} />,
    );
    expect(noneHtml).toContain("Скачать · 2,6 ГБ");
    expect(noneHtml).not.toContain("not_downloaded");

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
        initialSmartPaused
        initialStatus={{
          ...BASE,
          mode: "commands",
          smart: { ready: false, leftBytes: 1_400_000_000, progress: { done: 1_200_000_000, total: 2_600_000_000 } },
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
      <VoiceSection initialStatus={{ ...BASE, mode: "commands", error: "Network error" }} />,
    );
    expect(errHtml).toContain("Не удалось скачать");
    expect(errHtml).toContain("Повторить");
  });

  it("renders VoiceCheckPanel in plain words, quiet button, and no Pending badges", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<VoiceCheckPanel />);
    expect(html).toContain("Проверяет по шагам микрофон, распознавание и ответ");
    expect(html).toContain("Задаёт пробный вопрос: который час");
    expect(html).toContain("Показывает, что было бы сделано. Ничего не нажимается");
    expect(html).not.toContain("/health");
    expect(html).not.toContain("Ожидает");
    expect(html).not.toContain("btn-primary");
  });

  it("finds languages and mode in searchRegistry pointing to Essentials rows", () => {
    setLanguage("ru");
    expect(searchRegistry("режим").some((e) => e.anchor === "voice-smart")).toBe(true);
    expect(searchRegistry("языки").some((e) => e.anchor === "voice-langs-main")).toBe(true);
    expect(searchRegistry("горячая клавиша").some((e) => e.anchor === "voice-hotkey")).toBe(true);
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
