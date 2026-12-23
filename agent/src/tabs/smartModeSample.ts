/**
 * T73.2 Stage A v2: isolated sample data and types for Smart Mode & Connect Agent UI preview.
 * Stage B replaces this single file with real IPC data; normal builds do not import or show it.
 */

export type SmartAgentId = "claude" | "codex" | "antigravity";
export type SmartAgentStatus = "ready" | "login_needed" | "not_found";
export type SmartWhenMode = "fallback" | "always";
export type SmartSectionStatus = "searching" | "none" | "login_needed" | "ready";
export type ConnectAgentStatus = "waiting" | "connected" | "failed";

export interface SmartAgentEntry {
  id: SmartAgentId;
  name: string;
  status: SmartAgentStatus;
  installUrl: string;
}

export interface SmartSettingsData {
  enabled: boolean;
  status: SmartSectionStatus;
  selectedAgent: SmartAgentId;
  when: SmartWhenMode;
  agents: SmartAgentEntry[];
}

export interface ConnectAgentCommand {
  id: SmartAgentId;
  name: string;
  /** Shown on screen with token masked by dots. */
  displayCommand: string;
  /** Copied verbatim when clicking Copy (explicit placeholders in Stage A). */
  copyCommand: string;
  pasteHintKey:
    | "smart.connect_hint_claude"
    | "smart.connect_hint_codex"
    | "smart.connect_hint_antigravity";
}

export interface ConnectAgentData {
  status: ConnectAgentStatus;
  selectedAgent: SmartAgentId;
  agents: ConnectAgentCommand[];
  /** Shown inside collapsed "Show config" with token masked by dots. */
  displayConfig: string;
  /** Copied verbatim when clicking Copy inside "Show config". */
  copyConfig: string;
}

export type SmartTaskState =
  | "handing_off"
  | "working"
  | "confirm"
  | "done"
  | "cancelled"
  | "limit"
  | "timeout";

export interface SmartTaskStep {
  label: string;
  state: "done" | "running" | "pending" | "failed";
}

export interface SmartTaskCardData {
  id: string;
  agentName: string;
  heard: string;
  timeLabel: string;
  state: SmartTaskState;
  steps?: SmartTaskStep[];
  confirmPrompt?: string;
  confirmActionLabel?: string;
  resultText?: string;
  onAction?: () => void;
  onCancel?: () => void;
}

const TOKEN_MASK = "••••••••••••";
const TOKEN_PLACEHOLDER = "<YOUR_AISANA_TOKEN>";
const PORT_PLACEHOLDER = "<PORT>";

const BASE_AGENTS_READY: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "ready", installUrl: "https://docs.anthropic.com/en/docs/claude-code" },
  { id: "codex", name: "Codex", status: "login_needed", installUrl: "https://developers.openai.com/codex/cli" },
  { id: "antigravity", name: "Antigravity CLI", status: "not_found", installUrl: "https://antigravity.google/docs/cli" },
];

const BASE_AGENTS_LOGIN: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "login_needed", installUrl: "https://docs.anthropic.com/en/docs/claude-code" },
  { id: "codex", name: "Codex", status: "not_found", installUrl: "https://developers.openai.com/codex/cli" },
  { id: "antigravity", name: "Antigravity CLI", status: "not_found", installUrl: "https://antigravity.google/docs/cli" },
];

const BASE_AGENTS_NONE: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "not_found", installUrl: "https://docs.anthropic.com/en/docs/claude-code" },
  { id: "codex", name: "Codex", status: "not_found", installUrl: "https://developers.openai.com/codex/cli" },
  { id: "antigravity", name: "Antigravity CLI", status: "not_found", installUrl: "https://antigravity.google/docs/cli" },
];

export const SMART_SETTINGS_SAMPLES: Record<"off" | SmartSectionStatus, SmartSettingsData> = {
  off: {
    enabled: false,
    status: "ready",
    selectedAgent: "claude",
    when: "fallback",
    agents: BASE_AGENTS_READY,
  },
  searching: {
    enabled: true,
    status: "searching",
    selectedAgent: "claude",
    when: "fallback",
    agents: [],
  },
  none: {
    enabled: true,
    status: "none",
    selectedAgent: "claude",
    when: "fallback",
    agents: BASE_AGENTS_NONE,
  },
  login_needed: {
    enabled: true,
    status: "login_needed",
    selectedAgent: "claude",
    when: "fallback",
    agents: BASE_AGENTS_LOGIN,
  },
  ready: {
    enabled: true,
    status: "ready",
    selectedAgent: "claude",
    when: "fallback",
    agents: BASE_AGENTS_READY,
  },
};

export const SMART_MCP_CONFIG_DISPLAY = JSON.stringify(
  {
    mcpServers: {
      "aisana-screen": {
        url: `http://127.0.0.1:${PORT_PLACEHOLDER}/mcp`,
        headers: {
          Authorization: `Bearer ${TOKEN_MASK}`,
        },
      },
    },
  },
  null,
  2,
);

export const SMART_MCP_CONFIG_EXAMPLE = JSON.stringify(
  {
    mcpServers: {
      "aisana-screen": {
        url: `http://127.0.0.1:${PORT_PLACEHOLDER}/mcp`,
        headers: {
          Authorization: `Bearer ${TOKEN_PLACEHOLDER}`,
        },
      },
    },
  },
  null,
  2,
);

const CONNECT_AGENT_COMMANDS: ConnectAgentCommand[] = [
  {
    id: "claude",
    name: "Claude Code",
    displayCommand: `claude mcp add --transport http aisana-screen http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_MASK}"`,
    copyCommand: `claude mcp add --transport http aisana-screen http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_PLACEHOLDER}"`,
    pasteHintKey: "smart.connect_hint_claude",
  },
  {
    id: "codex",
    name: "Codex",
    displayCommand: `codex mcp add aisana-screen --url http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_MASK}"`,
    copyCommand: `codex mcp add aisana-screen --url http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_PLACEHOLDER}"`,
    pasteHintKey: "smart.connect_hint_codex",
  },
  {
    id: "antigravity",
    name: "Antigravity CLI",
    displayCommand: `agy mcp add aisana-screen --url http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_MASK}"`,
    copyCommand: `agy mcp add aisana-screen --url http://127.0.0.1:${PORT_PLACEHOLDER}/mcp --header "Authorization: Bearer ${TOKEN_PLACEHOLDER}"`,
    pasteHintKey: "smart.connect_hint_antigravity",
  },
];

export const CONNECT_AGENT_SAMPLES: Record<ConnectAgentStatus, ConnectAgentData> = {
  waiting: {
    status: "waiting",
    selectedAgent: "claude",
    agents: CONNECT_AGENT_COMMANDS,
    displayConfig: SMART_MCP_CONFIG_DISPLAY,
    copyConfig: SMART_MCP_CONFIG_EXAMPLE,
  },
  connected: {
    status: "connected",
    selectedAgent: "claude",
    agents: CONNECT_AGENT_COMMANDS,
    displayConfig: SMART_MCP_CONFIG_DISPLAY,
    copyConfig: SMART_MCP_CONFIG_EXAMPLE,
  },
  failed: {
    status: "failed",
    selectedAgent: "claude",
    agents: CONNECT_AGENT_COMMANDS,
    displayConfig: SMART_MCP_CONFIG_DISPLAY,
    copyConfig: SMART_MCP_CONFIG_EXAMPLE,
  },
};

export const SMART_TASK_SAMPLES: SmartTaskCardData[] = [
  {
    id: "st-handoff",
    agentName: "Claude Code",
    heard: "Собери таблицу расходов из трёх писем и сохрани в Excel",
    timeLabel: "сейчас",
    state: "handing_off",
  },
  {
    id: "st-working",
    agentName: "Claude Code",
    heard: "Найди в Chrome билеты в Астану на пятницу и сравни цены",
    timeLabel: "сейчас",
    state: "working",
    steps: [
      { label: "Читаю активное окно Chrome", state: "done" },
      { label: "Открываю результаты поиска", state: "running" },
      { label: "Собираю список вариантов", state: "pending" },
    ],
  },
  {
    id: "st-confirm",
    agentName: "Claude Code",
    heard: "Напиши Асету в Telegram, что опоздаю на 10 минут",
    timeLabel: "сегодня в 02:41",
    state: "confirm",
    confirmPrompt: "Асету в Telegram: «Опоздаю на 10 минут»",
    confirmActionLabel: "Отправить Асету",
    steps: [
      { label: "Telegram открыт", state: "done" },
      { label: "Сообщение набрано", state: "done" },
      { label: "Ожидается подтверждение отправки", state: "running" },
    ],
  },
  {
    id: "st-done",
    agentName: "Claude Code",
    heard: "Переименуй скриншоты на рабочем столе по датам",
    timeLabel: "сегодня в 02:30",
    state: "done",
    resultText: "Переименовано 6 файлов",
  },
  {
    id: "st-cancelled",
    agentName: "Claude Code",
    heard: "Отправь черновик письма команде",
    timeLabel: "сегодня в 02:18",
    state: "cancelled",
  },
  {
    id: "st-limit",
    agentName: "Claude Code",
    heard: "Заполни форму отчёта в браузере из файла notes.txt",
    timeLabel: "сегодня в 02:10",
    state: "limit",
  },
  {
    id: "st-timeout",
    agentName: "Claude Code",
    heard: "Разложи файлы из Загрузок по папкам за декабрь",
    timeLabel: "сегодня в 01:55",
    state: "timeout",
  },
];

export const SMART_TASK_SAMPLES_EN: SmartTaskCardData[] = [
  {
    id: "st-handoff",
    agentName: "Claude Code",
    heard: "Collect expenses from three emails into an Excel sheet",
    timeLabel: "now",
    state: "handing_off",
  },
  {
    id: "st-working",
    agentName: "Claude Code",
    heard: "Find Friday flights to Astana in Chrome and compare prices",
    timeLabel: "now",
    state: "working",
    steps: [
      { label: "Reading active Chrome window", state: "done" },
      { label: "Opening search results", state: "running" },
      { label: "Collecting price comparison", state: "pending" },
    ],
  },
  {
    id: "st-confirm",
    agentName: "Claude Code",
    heard: "Message Asset on Telegram that I will be 10 minutes late",
    timeLabel: "today at 02:41",
    state: "confirm",
    confirmPrompt: "To Asset on Telegram: “I will be 10 minutes late”",
    confirmActionLabel: "Send to Asset",
    steps: [
      { label: "Telegram opened", state: "done" },
      { label: "Message typed", state: "done" },
      { label: "Waiting for send confirmation", state: "running" },
    ],
  },
  {
    id: "st-done",
    agentName: "Claude Code",
    heard: "Rename desktop screenshots by date",
    timeLabel: "today at 02:30",
    state: "done",
    resultText: "Renamed 6 files",
  },
  {
    id: "st-cancelled",
    agentName: "Claude Code",
    heard: "Send the draft email to the team",
    timeLabel: "today at 02:18",
    state: "cancelled",
  },
  {
    id: "st-limit",
    agentName: "Claude Code",
    heard: "Fill the report form in the browser from notes.txt",
    timeLabel: "today at 02:10",
    state: "limit",
  },
  {
    id: "st-timeout",
    agentName: "Claude Code",
    heard: "Sort Downloads files into folders for December",
    timeLabel: "today at 01:55",
    state: "timeout",
  },
];

export function getSmartSettingsSample(key: string | null): SmartSettingsData | undefined {
  if (!key) return undefined;
  if (key in SMART_SETTINGS_SAMPLES) {
    return SMART_SETTINGS_SAMPLES[key as keyof typeof SMART_SETTINGS_SAMPLES];
  }
  return SMART_SETTINGS_SAMPLES.ready;
}

export function getConnectAgentSample(key: string | null): ConnectAgentData | undefined {
  if (!key) return undefined;
  if (key in CONNECT_AGENT_SAMPLES) {
    return CONNECT_AGENT_SAMPLES[key as ConnectAgentStatus];
  }
  return CONNECT_AGENT_SAMPLES.waiting;
}

export function getSmartTaskSamples(lang: string): SmartTaskCardData[] {
  return lang === "en" ? SMART_TASK_SAMPLES_EN : SMART_TASK_SAMPLES;
}
