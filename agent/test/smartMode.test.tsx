import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LANGUAGES, setLanguage, t, type McpCommand, type TaskCard } from "@aisana/shared";
import { formatTaskCardTitle, formatTaskStepLabel } from "../src/tabs/agentCardText";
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
  configShown: '{"mcpServers":{"aisana-screen":{"serverUrl":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer ••••••••"}}}}',
  configCopy: '{"mcpServers":{"aisana-screen":{"serverUrl":"http://127.0.0.1:9247/mcp","headers":{"Authorization":"Bearer SECRET_TOKEN_123"}}}}',
};

const AGENT_CARD_KEYS = [
  "talk.agent_screen_access_title",
  "voice.confirm.agent_screen",
  "voice.step.agent_read",
  "voice.step.agent_shot",
  "voice.step.agent_click",
  "voice.step.agent_click_target",
  "voice.step.agent_type",
  "voice.step.agent_key",
  "voice.step.agent_scroll",
  "voice.step.agent_open",
  "voice.step.agent_wait",
  "voice.step.agent_ask",
  "voice.reply.task_paused",
] as const;

const TECHNICAL_TOOL_RE =
  /\b(read_window|screenshot|click_xy|type_text|press_key|open_app|ask_user)\b/i;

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
        initialAgent="antigravity"
      />,
    );
    expect(cfgOnlyHtml).toContain("2. Добавь конфиг");
    expect(cfgOnlyHtml).toContain("%USERPROFILE%\\.gemini\\config\\mcp_config.json");
    expect(cfgOnlyHtml).toContain("serverUrl");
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

  it("renders live TalkTab agent TaskCards with consent title, answer textarea, escaped name, and visible error state", () => {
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
        id: "ag-ask",
        source: "agent",
        agent: "Claude Code",
        heard: "Claude Code",
        state: "confirm",
        confirm: {
          key: "voice.confirm.agent_question",
          args: { text: "Какую папку выбрать?" },
          physicalOnly: true,
          answer: true,
        },
        steps: [
          { key: "voice.step.agent_read", state: "done" },
          { key: "voice.step.agent_shot", state: "done" },
          { key: "voice.step.agent_type", state: "done" },
          { key: "voice.step.agent_ask", state: "running" },
        ],
        startedAt: now - 10_000,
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
    expect(html).toContain("Доступ к экрану");
    expect(html).not.toContain("read_window");
    expect(html).not.toContain("click(btn)");
    expect(html).toContain("Нажать «btn»");
    expect(html).not.toContain("<img src=x");
    expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(html).toContain("Разрешить");
    expect(html).toContain("Подтверди нажатием");
    expect(html).toContain("Защищённая программа");
    expect(html).toContain("talk-agent-name");
    // Agent ask_user answer field: textarea (no autofocus), Answer + Decline
    expect(html).toContain("Какую папку выбрать?");
    expect(html).toContain("<textarea");
    expect(html.toLowerCase()).not.toContain("autofocus");
    expect(html).toContain("Ответить");
    expect(html).toContain("Отказаться");
  });

  it("translates raw tool names in heard/steps and never exposes typed text", () => {
    setLanguage("ru");
    const card: TaskCard = {
      id: "ag-t",
      source: "agent",
      agent: "Claude Code",
      heard: "read_window",
      state: "working",
      steps: [],
      startedAt: Date.now(),
    };
    expect(formatTaskCardTitle(card)).toBe("Прочитать окно");
    expect(formatTaskStepLabel({ label: "screenshot", state: "done" })).toBe("Снимок окна");
    expect(formatTaskStepLabel({ label: "click_xy 10 20", state: "done" })).toBe("Нажать");
    expect(formatTaskStepLabel({ label: 'click "Отправить"', state: "done" })).toBe("Нажать «Отправить»");
    expect(formatTaskStepLabel({ key: "voice.step.agent_click", args: { target: "OK" }, state: "done" })).toBe("Нажать «OK»");
    expect(formatTaskStepLabel({ label: 'type_text "SUPER_SECRET_PASSWORD"', state: "done" })).toBe("Напечатать текст");
    expect(formatTaskStepLabel({ key: "voice.step.agent_type", args: { text: "SECRET" }, state: "done" })).toBe("Напечатать текст");
    expect(formatTaskStepLabel({ label: "press_key Enter", state: "done" })).toBe("Нажать «Enter»");
    expect(formatTaskStepLabel({ label: "open_app Telegram", state: "done" })).toBe("Открыть Telegram");
    expect(formatTaskStepLabel({ label: "scroll", state: "done" })).toBe("Прокрутить");
    expect(formatTaskStepLabel({ label: "wait", state: "done" })).toBe("Подождать");
    expect(formatTaskStepLabel({ label: "ask_user", state: "done" })).toBe("Вопрос");
  });

  it("contains no technical tool names in agent card/step keys across all 11 languages", () => {
    for (const lang of LANGUAGES) {
      setLanguage(lang);
      for (const key of AGENT_CARD_KEYS) {
        const value = t(key, { agent: "Claude Code", target: "OK", key: "Enter", name: "Telegram" });
        expect(value, `${lang}:${key}`).not.toMatch(TECHNICAL_TOOL_RE);
      }
    }
    setLanguage("ru");
    expect(t("voice.reply.task_paused")).toBe("Мышь у тебя, я жду");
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
