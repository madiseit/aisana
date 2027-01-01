import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage } from "@aisana/shared";
import {
  SMART_TASK_HOVER_CLOSE_MS,
  SMART_TASK_HOVER_OPEN_MS,
  SMART_TASK_MAX_VISIBLE_STEPS,
  SmartConsentModal,
  SmartModeRow,
  SmartTaskCard,
  TEXT_TOOL_COUNTER_THRESHOLD,
  TEXT_TOOL_MAX_CHARS,
  TextToolPanel,
} from "../src";

const LANGS = [
  { code: "en", label: "английский" },
  { code: "ru", label: "русский" },
  { code: "pt-BR", label: "португальский (Бразилия)" },
];

describe("T79.2 TextToolPanel", () => {
  beforeEach(() => setLanguage("ru"));

  it("disables actions when source is empty and hides counter & language picker", () => {
    const html = renderToStaticMarkup(
      <TextToolPanel
        source=""
        action="translate"
        state="empty"
        targetLang="en"
        langOptions={LANGS}
      />,
    );
    expect(html).toContain('disabled=""');
    expect(html).not.toContain("/ 6000");
    expect(html).not.toContain("<select");
  });

  it("offers the actions for a selected text that has no result yet", () => {
    const html = renderToStaticMarkup(
      <TextToolPanel source="The meeting starts at five." action="translate" state="empty" targetLang="en" langOptions={LANGS} />,
    );
    expect(html).not.toContain('disabled=""');
  });

  it("uses colon language picker only for translate and renders indeterminate progress with Stop", () => {
    const working = renderToStaticMarkup(
      <TextToolPanel
        source="Привет, мир!"
        action="translate"
        state="working"
        targetLang="en"
        langOptions={LANGS}
      />,
    );
    expect(working).toContain("Перевести на: английский");
    expect(working).toContain('role="progressbar"');
    expect(working).toContain("Стоп");

    const fixResult = renderToStaticMarkup(
      <TextToolPanel
        source="Привет, мир!"
        action="fix"
        state="result"
        targetLang="en"
        langOptions={LANGS}
        result="Привет, мир!"
      />,
    );
    expect(fixResult).not.toContain("<select");
    expect(fixResult).not.toContain("Заменить");
  });

  it("shows exact character counter near limit and Replace only when editable", () => {
    const longText = "а".repeat(TEXT_TOOL_COUNTER_THRESHOLD + 12);
    const html = renderToStaticMarkup(
      <TextToolPanel
        source={longText}
        action="translate"
        state="result"
        targetLang="en"
        langOptions={LANGS}
        result="Hello"
        canReplace
      />,
    );
    expect(html).toContain(`${longText.length} / ${TEXT_TOOL_MAX_CHARS}`);
    expect(html).toContain("Заменить");
    expect(html).toContain("Скопировать");
  });
});

describe("T80.9 SmartTaskCard compact one-line capsule (§14.20)", () => {
  beforeEach(() => setLanguage("ru"));

  it("exports exact DESIGN §14.20 hover timing constants", () => {
    expect(SMART_TASK_HOVER_OPEN_MS).toBe(300);
    expect(SMART_TASK_HOVER_CLOSE_MS).toBe(400);
  });

  it("renders before-first-step as ring + Stop icon only (no text, no progress bar)", () => {
    const html = renderToStaticMarkup(
      <SmartTaskCard
        request="Открой калькулятор"
        status="running"
        steps={[]}
        ringSlot={<span data-ring="1" />}
      />,
    );
    expect(html).toContain("is-compact");
    expect(html).toContain("is-ring-only");
    expect(html).toContain('aria-live="polite"');
    expect(html).toContain('aria-label="Стоп"');
    expect(html).toContain('title="Стоп"');
    expect(html).not.toContain("Работаю…");
    expect(html).not.toContain("Открой калькулятор</div>");
    expect(html).not.toContain('role="progressbar"');
  });

  it("shows current step verbatim in compact mode with ellipsis class and no step list", () => {
    const longStep = "Открываю длинное название окна приложения с дополнительными параметрами";
    const html = renderToStaticMarkup(
      <SmartTaskCard
        request="Длинная просьба пользователя"
        status="running"
        steps={[
          { id: "1", label: "Открыть меню", state: "done" },
          { id: "2", label: longStep, state: "current" },
        ]}
      />,
    );
    expect(html).toContain(longStep);
    expect(html).toContain("island100-compact-text");
    expect(html).not.toContain("Открыть меню");
    expect(html).not.toContain('role="progressbar"');
  });

  it("renders paused with Resume and Stop icon buttons", () => {
    const html = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="paused" steps={[]} />,
    );
    expect(html).toContain("Пауза");
    expect(html).toContain('aria-label="Продолжить"');
    expect(html).toContain('aria-label="Стоп"');
  });

  it("renders short outcome, 3-line outcome, and checkmark-only done without reply", () => {
    const shortDone = renderToStaticMarkup(
      <SmartTaskCard request="17 * 23" status="done" summary="391" steps={[]} />,
    );
    expect(shortDone).toContain("is-compact");
    expect(shortDone).toContain("391");
    expect(shortDone).not.toContain("is-multiline");

    const multiDone = renderToStaticMarkup(
      <SmartTaskCard
        request="Создай папку"
        status="done"
        summary="Папка «Архив» создана в Документах, туда перенесены три последних файла с прошлого месяца."
        steps={[]}
      />,
    );
    expect(multiDone).toContain("is-multiline");

    const silentDone = renderToStaticMarkup(
      <SmartTaskCard request="Сделай" status="done" steps={[]} />,
    );
    expect(silentDone).toContain("island100-compact-check");
    expect(silentDone).toContain('aria-label="Готово"');
  });

  it("renders failed, offline, and limit compact states accurately", () => {
    const failed = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="failed" summary="Не нашла кнопку" steps={[]} />,
    );
    expect(failed).toContain("Не нашла кнопку");
    expect(failed).toContain('aria-label="Повторить"');

    const failedNoRetry = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="failed" summary="Нельзя повторить" canRetry={false} steps={[]} />,
    );
    expect(failedNoRetry).not.toContain('aria-label="Повторить"');

    const offline = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="offline" steps={[]} />,
    );
    expect(offline).toContain("Нет сети");
    expect(offline).toContain('aria-label="Повторить"');

    const limitTimed = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="limit" limitResetTime="14:30" steps={[]} />,
    );
    expect(limitTimed).toContain("Лимит до 14:30");
    expect(limitTimed).not.toContain('aria-label="Повторить"');

    const limitNoTime = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="limit" steps={[]} />,
    );
    expect(limitNoTime).toContain("Лимит кончился");
  });

  it("auto-expands confirm_send immediately without truncating text", () => {
    const msg = "Привет! Встречу перенесли на пятницу в 15:00, буду точно вовремя.";
    const html = renderToStaticMarkup(
      <SmartTaskCard
        request="Отправь сообщение"
        status="confirm_send"
        steps={[]}
        confirm={{ recipient: "Асет · WhatsApp", text: msg }}
      />,
    );
    expect(html).toContain("is-expanded");
    expect(html).not.toContain("is-compact");
    expect(html).toContain("Отправить?");
    expect(html).toContain(msg);
  });
});

describe("T80.5 SmartTaskCard expanded, SmartModeRow, SmartConsentModal", () => {
  beforeEach(() => setLanguage("ru"));

  it("shows at most 5 visible steps with indeterminate progress while running", () => {
    const steps = Array.from({ length: 7 }, (_, i) => ({
      id: `s${i}`,
      label: `Шаг ${i + 1}`,
      state: i < 5 ? ("done" as const) : i === 5 ? ("current" as const) : ("pending" as const),
    }));
    const html = renderToStaticMarkup(
      <SmartTaskCard defaultExpanded request="Открой калькулятор" status="running" steps={steps} />,
    );
    const matches = html.match(/<li\b/g) ?? [];
    expect(matches).toHaveLength(SMART_TASK_MAX_VISIBLE_STEPS);
    expect(html).not.toContain("Шаг 1");
    expect(html).toContain("Шаг 7");
    expect(html).toContain('role="progressbar"');
    expect(html).toContain("Уточнить на ходу…");
  });

  it("shows large result with collapsed steps on done, and close button on finished states", () => {
    const doneHtml = renderToStaticMarkup(
      <SmartTaskCard
        defaultExpanded
        request="Открой калькулятор и посчитай"
        status="done"
        summary="17 × 23 = 391"
        steps={[{ id: "s1", label: "Открыть Калькулятор", state: "done" }]}
      />,
    );
    expect(doneHtml).toContain("17 × 23 = 391");
    expect(doneHtml).toContain("Показать шаги");
    expect(doneHtml).not.toContain("Открыть Калькулятор");
    expect(doneHtml).toContain("Закрыть");
  });

  it("renders expanded failed and limit states with reason + doneSummary", () => {
    const failHtml = renderToStaticMarkup(
      <SmartTaskCard defaultExpanded request="Задача" status="failed" summary="Окно закрылось." doneSummary="Калькулятор уже открыт." steps={[]} />,
    );
    expect(failHtml).toContain("Окно закрылось.");
    expect(failHtml).toContain("Калькулятор уже открыт.");
    expect(failHtml).toContain("Закрыть");

    const limitTimed = renderToStaticMarkup(
      <SmartTaskCard defaultExpanded request="Задача" status="limit" provider="chatgpt" limitResetTime="14:30" steps={[]} />,
    );
    expect(limitTimed).toContain("Лимит ChatGPT кончился, обновится в 14:30");

    const limitNoTime = renderToStaticMarkup(
      <SmartTaskCard defaultExpanded request="Задача" status="limit" provider="chatgpt" steps={[]} />,
    );
    expect(limitNoTime).toContain("Лимит ChatGPT кончился");
    expect(limitNoTime).not.toContain("обновится в");
  });

  it("renders SmartModeRow toggle, ChatGPT states, status-only Claude Code, and collapsed Advanced", () => {
    const html = renderToStaticMarkup(
      <SmartModeRow
        use="claude"
        chatgpt="signing_in"
        claude="ready"
        modelName="gpt-6.2-sol"
        effortLabel="Среднее"
      />,
    );
    expect(html).toContain('role="switch"');
    expect(html).toContain("Входим…");
    expect(html).toContain("Отмена");
    expect(html).toContain("Подключён");
    expect(html).not.toContain("gpt-6.2-sol");
    expect(html).toContain("Дополнительно");
  });

  it("renders full consent dialog including text you ask to work on", () => {
    const html = renderToStaticMarkup(<SmartConsentModal />);
    expect(html).toContain('role="dialog"');
    expect(html).toContain("текст, с которым просишь поработать");
    expect(html).toContain("OpenAI (ChatGPT)");
    expect(html).toContain("Anthropic (Claude Code)");
  });
});
