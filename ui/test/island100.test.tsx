import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { setLanguage } from "@aisana/shared";
import {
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

describe("T80.5 SmartTaskCard, SmartModeRow, SmartConsentModal", () => {
  beforeEach(() => setLanguage("ru"));

  it("shows at most 5 visible steps with indeterminate progress while running", () => {
    const steps = Array.from({ length: 7 }, (_, i) => ({
      id: `s${i}`,
      label: `Шаг ${i + 1}`,
      state: i < 5 ? ("done" as const) : i === 5 ? ("current" as const) : ("pending" as const),
    }));
    const html = renderToStaticMarkup(
      <SmartTaskCard request="Открой калькулятор" status="running" steps={steps} />,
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

  it("renders paused, confirm_send, failed, offline and limit (with and without time)", () => {
    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="paused" steps={[]} />),
    ).toContain("Продолжить");

    const confirmHtml = renderToStaticMarkup(
      <SmartTaskCard
        request="Задача"
        status="confirm_send"
        steps={[]}
        confirm={{ recipient: "Асет", text: "Буду через 10 минут" }}
      />,
    );
    expect(confirmHtml).toContain("Отправить?");

    const failHtml = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="failed" summary="Окно закрылось." doneSummary="Калькулятор уже открыт." steps={[]} />,
    );
    expect(failHtml).toContain("Окно закрылось.");
    expect(failHtml).toContain("Калькулятор уже открыт.");
    expect(failHtml).toContain("Закрыть");

    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="offline" steps={[]} />),
    ).toContain("Нет сети");

    const limitTimed = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="limit" provider="chatgpt" limitResetTime="14:30" steps={[]} />,
    );
    expect(limitTimed).toContain("Лимит ChatGPT кончился, обновится в 14:30");

    const limitNoTime = renderToStaticMarkup(
      <SmartTaskCard request="Задача" status="limit" provider="chatgpt" steps={[]} />,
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
    expect(html).not.toContain("Войти через ChatGPT");
    expect(html).toContain("Дополнительно");

    expect(
      renderToStaticMarkup(<SmartModeRow use="off" chatgpt="sign_again" claude="missing" />),
    ).toContain("Не установлен");
    expect(
      renderToStaticMarkup(<SmartModeRow use="off" chatgpt="signed_out" claude="sign_in" />),
    ).toContain("Нужен вход в Claude Code");
  });

  it("renders full consent dialog including text you ask to work on", () => {
    const html = renderToStaticMarkup(<SmartConsentModal />);
    expect(html).toContain('role="dialog"');
    expect(html).toContain("текст, с которым просишь поработать");
    expect(html).toContain("OpenAI (ChatGPT)");
    expect(html).toContain("Anthropic (Claude Code)");
    expect(html).toContain("Содержимое защищённых программ и поля паролей.");
  });
});
