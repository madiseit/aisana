import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { setLanguage, type McpCommand, type TaskCard } from "@aisana/shared";
import ConnectAgentSection from "../src/tabs/ConnectAgentSection";
import SmartModeSection from "../src/tabs/SmartModeSection";
import SmartTaskCard from "../src/tabs/SmartTaskCard";
import TalkTab from "../src/tabs/TalkTab";
import {
  SMART_SETTINGS_SAMPLES,
  getSmartTaskSamples,
} from "../src/tabs/smartModeSample";

const SAMPLE_CLI_CMD: McpCommand = {
  shown: 'claude mcp add --transport http aisana-screen http://127.0.0.1:9247/mcp --header "Authorization: Bearer ••••••••"',
  copy: 'claude mcp add --transport http aisana-screen http://127.0.0.1:9247/mcp --header "Authorization: Bearer SECRET_TOKEN_123"',
  configShown: '{"mcpServers":{"aisana-screen":{"url":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer ••••••••"}}}}',
  configCopy: '{"mcpServers":{"aisana-screen":{"url":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer SECRET_TOKEN_123"}}}}',
};

const SAMPLE_CONFIG_ONLY_CMD: McpCommand = {
  shown: "",
  copy: "",
  configShown: '{"mcpServers":{"aisana-screen":{"url":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer ••••••••"}}}}',
  configCopy: '{"mcpServers":{"aisana-screen":{"url":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer SECRET_TOKEN_123"}}}}',
};

describe("T73.2 Stage B ConnectAgentSection + Smart Mode UI", () => {
  it("renders ConnectAgentSection off/waiting/config-only/connected/failed without exposing token in DOM", () => {
    setLanguage("ru");

    const offHtml = renderToStaticMarkup(
      <ConnectAgentSection initialInfo={{ on: false, state: "off" }} />,
    );
    expect(offHtml).toContain("Доступ для агента");
    expect(offHtml).not.toContain("1. Выбери агента");
    expect(offHtml).not.toContain("Ждём подключения");

    const waitingHtml = renderToStaticMarkup(
      <ConnectAgentSection
        initialInfo={{ on: true, state: "waiting" }}
        initialCommand={SAMPLE_CLI_CMD}
      />,
    );
    expect(waitingHtml).toContain("Подключить своего агента");
    expect(waitingHtml).toContain("Claude Code");
    expect(waitingHtml).toContain("Codex");
    expect(waitingHtml).toContain("Antigravity CLI");
    expect(waitingHtml).toContain("••••••••");
    expect(waitingHtml).not.toContain("SECRET_TOKEN_123");
    expect(waitingHtml).toContain("Показать конфиг");
    expect(waitingHtml).toContain("Ждём подключения");

    const cfgOnlyHtml = renderToStaticMarkup(
      <ConnectAgentSection
        initialInfo={{ on: true, state: "waiting" }}
        initialCommand={SAMPLE_CONFIG_ONLY_CMD}
      />,
    );
    expect(cfgOnlyHtml).toContain("mcpServers");
    expect(cfgOnlyHtml).not.toContain("SECRET_TOKEN_123");
    expect(cfgOnlyHtml).not.toContain("Показать конфиг");

    const connectedHtml = renderToStaticMarkup(
      <ConnectAgentSection
        initialInfo={{ on: true, state: "connected", client: "Claude Code", lastSeenAt: Date.now() - 60_000 }}
        initialCommand={SAMPLE_CLI_CMD}
      />,
    );
    expect(connectedHtml).toContain("Подключено");
    expect(connectedHtml).toContain("Claude Code");
    expect(connectedHtml).toContain("Последний запрос:");
    expect(connectedHtml).toContain("Отключить");
    expect(connectedHtml).toContain("Показать шаги");
    expect(connectedHtml).not.toContain("SECRET_TOKEN_123");

    const failedHtml = renderToStaticMarkup(
      <ConnectAgentSection
        initialInfo={{ on: true, state: "failed" }}
        initialCommand={SAMPLE_CLI_CMD}
      />,
    );
    expect(failedHtml).toContain("Не получилось");
    expect(failedHtml).toContain("Неверный токен или адрес");
  });

  it("renders live TalkTab agent TaskCards with consent, plain-text escaped name, and visible error state", () => {
    setLanguage("ru");
    const now = Date.now();
    const cards: TaskCard[] = [
      {
        id: "ag-1",
        source: "agent",
        agent: "<img src=x onerror=alert(1)> VeryLongAgentNameForTruncationTest",
        heard: "read_window",
        state: "confirm",
        confirm: {
          key: "voice.confirm.agent_screen",
          args: { agent: "<img src=x onerror=alert(1)>" },
          physicalOnly: true,
        },
        steps: [],
        startedAt: now,
      },
      {
        id: "ag-err",
        source: "agent",
        agent: "Claude Code",
        heard: "click(btn)",
        state: "failed",
        reply: "Защищённая программа",
        steps: [],
        startedAt: now - 30_000,
      },
    ];
    const html = renderToStaticMarkup(<TalkTab initialCards={cards} theme="dark" />);
    expect(html).not.toContain("<img src=x");
    expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(html).toContain("Разрешить");
    expect(html).toContain("Подтверди нажатием");
    expect(html).toContain("Защищённая программа");
    expect(html).toContain("talk-agent-name");
  });

  it("keeps SmartModeSection and SmartTaskCard preview samples intact for VITE_SMART_DEMO", () => {
    setLanguage("ru");
    const noneHtml = renderToStaticMarkup(<SmartModeSection data={SMART_SETTINGS_SAMPLES.none} />);
    expect(noneHtml).toContain("Antigravity CLI");
    expect(noneHtml).not.toContain("Защищённые программы закрашены.");
    const ruHtml = renderToStaticMarkup(<div>{getSmartTaskSamples("ru").map((c) => <SmartTaskCard key={c.id} card={c} />)}</div>);
    expect(ruHtml).toContain("через Claude Code");
  });
});
