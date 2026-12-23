import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import SmartModeSection from "../src/tabs/SmartModeSection";
import SmartTaskCard from "../src/tabs/SmartTaskCard";
import McpConnectRow from "../src/tabs/McpConnectRow";
import {
  SMART_MCP_CONFIG_EXAMPLE,
  SMART_SETTINGS_SAMPLES,
  getSmartTaskSamples,
} from "../src/tabs/smartModeSample";

describe("T73.2 Stage A Smart Mode UI", () => {
  it("renders all five SmartModeSection states in Russian without pills or foreign logos", () => {
    setLanguage("ru");

    const offHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.off} />);
    expect(offHtml).toContain("Умный режим");
    expect(offHtml).not.toContain("smart-mode-body");

    const searchingHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.searching} />);
    expect(searchingHtml).toContain("Ищем агентов на этом ПК");

    const noneHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.none} />);
    expect(noneHtml).toContain("не найдены Claude Code, Codex или Gemini CLI");
    expect(noneHtml).toContain("Как установить");

    const loginHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.login_needed} />);
    expect(loginHtml).toContain("Нужно войти");
    expect(loginHtml).toContain("Войди в выбранный агент в терминале");

    const readyHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.ready} />);
    expect(readyHtml).toContain("Вошли");
    expect(readyHtml).toContain("Когда сама не справилась");
    expect(readyHtml).toContain("Всегда для задач на экране");
    expect(readyHtml).toContain("Защищённые программы закрашены.");
    expect(readyHtml).not.toContain("talk-pill");
  });

  it("renders all seven SmartTaskCard states with quiet agent attribution in RU and EN", () => {
    setLanguage("ru");
    const ruCards = getSmartTaskSamples("ru");
    expect(ruCards).toHaveLength(7);
    const ruHtml = renderToStaticMarkup(<div>{ruCards.map((c) => <SmartTaskCard key={c.id} card={c} />)}</div>);
    expect(ruHtml).toContain("через Claude Code");
    expect(ruHtml).toContain("передаю агенту");
    expect(ruHtml).toContain("Отправить Асету");
    expect(ruHtml).toContain("Отмена");
    expect(ruHtml).toContain("Повторить локально");
    expect(ruHtml).toContain("Повторить");
    expect(ruHtml).toContain("готово");
    expect(ruHtml).toContain("отменено");

    setLanguage("en");
    const enHtml = renderToStaticMarkup(<div>{getSmartTaskSamples("en").map((c) => <SmartTaskCard key={c.id} card={c} />)}</div>);
    expect(enHtml).toContain("via Claude Code");
    expect(enHtml).toContain("handing off to agent");
    expect(enHtml).toContain("Retry locally");
  });

  it("renders McpConnectRow with explicit placeholders only", () => {
    setLanguage("ru");
    const html = renderToStaticMarkup(<McpConnectRow configExample={SMART_MCP_CONFIG_EXAMPLE} defaultOpen />);
    expect(html).toContain("Подключить Aisana к своему агенту");
    expect(html).toContain("&lt;PORT&gt;");
    expect(html).toContain("&lt;YOUR_AISANA_TOKEN&gt;");
    expect(html).toContain("Копировать");
  });
});
