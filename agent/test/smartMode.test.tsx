import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage } from "@aisana/shared";
import ConnectAgentSection from "../src/tabs/ConnectAgentSection";
import SmartModeSection from "../src/tabs/SmartModeSection";
import SmartTaskCard from "../src/tabs/SmartTaskCard";
import {
  CONNECT_AGENT_SAMPLES,
  SMART_SETTINGS_SAMPLES,
  getSmartTaskSamples,
} from "../src/tabs/smartModeSample";

describe("T73.2 Stage A v2 Smart Mode & Connect Agent UI", () => {
  it("renders all five SmartModeSection states in Russian with Antigravity CLI and no Gemini CLI", () => {
    setLanguage("ru");

    const offHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.off} />);
    expect(offHtml).toContain("Умный режим");
    expect(offHtml).not.toContain("smart-mode-body");

    const searchingHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.searching} />);
    expect(searchingHtml).toContain("Ищем агентов на этом ПК");

    const noneHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.none} />);
    expect(noneHtml).toContain("не найдены Claude Code, Codex или Antigravity CLI");
    expect(noneHtml).not.toContain("Gemini CLI");
    expect(noneHtml).toContain("Как установить");
    expect(noneHtml).not.toContain("Защищённые программы закрашены.");

    const loginHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.login_needed} />);
    expect(loginHtml).toContain("Нужно войти");
    expect(loginHtml).toContain("Войди в выбранный агент в терминале");

    const readyHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.ready} />);
    expect(readyHtml).toContain("Вход выполнен");
    expect(readyHtml).toContain("Antigravity CLI");
    expect(readyHtml).not.toContain("Gemini CLI");
    expect(readyHtml).toContain("Когда сама не справилась");
    expect(readyHtml).toContain("Всегда для задач на экране");
    expect(readyHtml).toContain("Защищённые программы закрашены.");
    expect(readyHtml).not.toContain("talk-pill");
  });

  it("renders all seven SmartTaskCard states with gender-neutral steps and quiet attribution", () => {
    setLanguage("ru");
    const ruCards = getSmartTaskSamples("ru");
    expect(ruCards).toHaveLength(7);
    const ruHtml = renderToStaticMarkup(<div>{ruCards.map((c) => <SmartTaskCard key={c.id} card={c} />)}</div>);
    expect(ruHtml).toContain("через Claude Code");
    expect(ruHtml).toContain("передаю агенту");
    expect(ruHtml).toContain("Telegram открыт");
    expect(ruHtml).toContain("Сообщение набрано");
    expect(ruHtml).toContain("Отправить Асету");
    expect(ruHtml).toContain("Отмена");
    expect(ruHtml).toContain("Повторить локально");
    expect(ruHtml).toContain("Повторить");
    expect(ruHtml).toContain("готово");
    expect(ruHtml).toContain("отменено");
    expect(ruHtml).toContain("smart-confirm-prompt");
    expect(ruHtml).toContain("smart-left-action");

    setLanguage("en");
    const enHtml = renderToStaticMarkup(<div>{getSmartTaskSamples("en").map((c) => <SmartTaskCard key={c.id} card={c} />)}</div>);
    expect(enHtml).toContain("via Claude Code");
    expect(enHtml).toContain("handing off to agent");
    expect(enHtml).toContain("Telegram opened");
    expect(enHtml).toContain("Message typed");
    expect(enHtml).toContain("Retry locally");
  });

  it("renders ConnectAgentSection in all three statuses with masked token on screen", () => {
    setLanguage("ru");

    const waitingHtml = renderToStaticMarkup(<ConnectAgentSection data={CONNECT_AGENT_SAMPLES.waiting} />);
    expect(waitingHtml).toContain("Подключить своего агента");
    expect(waitingHtml).toContain("Защищённые программы ему недоступны.");
    expect(waitingHtml).toContain("Claude Code");
    expect(waitingHtml).toContain("Codex");
    expect(waitingHtml).toContain("Antigravity CLI");
    expect(waitingHtml).not.toContain("Gemini CLI");
    expect(waitingHtml).toContain("••••••••••••");
    expect(waitingHtml).not.toContain("YOUR_AISANA_TOKEN");
    expect(waitingHtml).toContain("Копировать");
    expect(waitingHtml).toContain("Показать конфиг");
    expect(waitingHtml).toContain("Ждём подключения");

    const connectedHtml = renderToStaticMarkup(<ConnectAgentSection data={CONNECT_AGENT_SAMPLES.connected} />);
    expect(connectedHtml).toContain("Подключено");
    expect(connectedHtml).toContain("Отключить");

    const failedHtml = renderToStaticMarkup(<ConnectAgentSection data={CONNECT_AGENT_SAMPLES.failed} />);
    expect(failedHtml).toContain("Не получилось");
    expect(failedHtml).toContain("Проверить снова");
  });
});
