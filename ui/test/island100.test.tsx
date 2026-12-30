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
  { code: "en", label: "English" },
  { code: "ru", label: "Русский" },
  { code: "pt-BR", label: "Português (Brasil)" },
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

  it("shows language picker only for translate and renders indeterminate progress with Stop", () => {
    const working = renderToStaticMarkup(
      <TextToolPanel
        source="Привет, мир!"
        action="translate"
        state="working"
        targetLang="en"
        langOptions={LANGS}
      />,
    );
    expect(working).toContain("<select");
    expect(working).toContain('role="progressbar"');
    expect(working).toContain("Стоп");
    expect(working).not.toContain("width:58%");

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

  it("renders error and no_smart states cleanly", () => {
    const errHtml = renderToStaticMarkup(
      <TextToolPanel source="Hello" action="translate" state="error" targetLang="ru" langOptions={LANGS} />,
    );
    expect(errHtml).toContain("Повторить");

    const noSmartHtml = renderToStaticMarkup(
      <TextToolPanel source="Hello" action="translate" state="no_smart" targetLang="ru" langOptions={LANGS} downloadSize="2,6 ГБ" />,
    );
    expect(noSmartHtml).toContain("Для работы с текстом нужны умные ответы");
    expect(noSmartHtml).toContain("Скачать · 2,6 ГБ");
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

  it("renders paused, confirm_send, done, failed, offline and limit states", () => {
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
    expect(confirmHtml).toContain("Асет");

    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="done" steps={[]} />),
    ).toContain("Готово");

    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="failed" steps={[]} />),
    ).toContain("Не получилось");

    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="offline" steps={[]} />),
    ).toContain("Нет сети");

    expect(
      renderToStaticMarkup(<SmartTaskCard request="Задача" status="limit" steps={[]} limitResetTime="14:30" />),
    ).toContain("Лимит обновится в 14:30");
  });

  it("renders single provider rows and hides model/effort by default", () => {
    const html = renderToStaticMarkup(
      <SmartModeRow
        active="claude"
        providers={[
          { id: "chatgpt", connected: false },
          { id: "claude", connected: true },
        ]}
        modelName="gpt-6.2-sol"
        effortLabel="Среднее"
      />,
    );
    expect(html).toContain("Сложные задачи на экране делает большая модель по твоей подписке.");
    expect(html).not.toContain("gpt-6.2-sol");
    expect(html).not.toContain("Войти через ChatGPT");
    expect(html).toContain("Войти");
    expect(html).toContain("Дополнительно");
  });

  it("renders full consent dialog with adjacent labels and both providers", () => {
    const html = renderToStaticMarkup(<SmartConsentModal />);
    expect(html).toContain('role="dialog"');
    expect(html).toContain("OpenAI (ChatGPT)");
    expect(html).toContain("Anthropic (Claude Code)");
    expect(html).toContain("Содержимое защищённых программ и поля паролей.");
    expect(html).toContain("Включить");
    expect(html).toContain("Отмена");
  });
});
