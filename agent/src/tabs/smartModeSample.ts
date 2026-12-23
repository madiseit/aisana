/**
 * T73.2 Stage A: isolated sample data and types for Smart Mode UI preview.
 * Stage B replaces this single file with real IPC data; normal builds do not import or show it.
 */

export type SmartAgentId = "claude" | "codex" | "gemini";
export type SmartAgentStatus = "ready" | "login_needed" | "not_found";
export type SmartWhenMode = "fallback" | "always";
export type SmartSectionStatus = "searching" | "none" | "login_needed" | "ready";

export interface SmartAgentEntry {
  id: SmartAgentId;
  name: string;
  status: SmartAgentStatus;
  installHintKey: "smart.install_claude" | "smart.install_codex" | "smart.install_gemini";
}

export interface SmartSettingsData {
  enabled: boolean;
  status: SmartSectionStatus;
  selectedAgent: SmartAgentId;
  when: SmartWhenMode;
  agents: SmartAgentEntry[];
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

const BASE_AGENTS_READY: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "ready", installHintKey: "smart.install_claude" },
  { id: "codex", name: "Codex", status: "login_needed", installHintKey: "smart.install_codex" },
  { id: "gemini", name: "Gemini CLI", status: "not_found", installHintKey: "smart.install_gemini" },
];

const BASE_AGENTS_LOGIN: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "login_needed", installHintKey: "smart.install_claude" },
  { id: "codex", name: "Codex", status: "not_found", installHintKey: "smart.install_codex" },
  { id: "gemini", name: "Gemini CLI", status: "not_found", installHintKey: "smart.install_gemini" },
];

const BASE_AGENTS_NONE: SmartAgentEntry[] = [
  { id: "claude", name: "Claude Code", status: "not_found", installHintKey: "smart.install_claude" },
  { id: "codex", name: "Codex", status: "not_found", installHintKey: "smart.install_codex" },
  { id: "gemini", name: "Gemini CLI", status: "not_found", installHintKey: "smart.install_gemini" },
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
      { label: "Открыл Telegram", state: "done" },
      { label: "Набрал сообщение", state: "done" },
      { label: "Жду подтверждения отправки", state: "running" },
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
      { label: "Opened Telegram", state: "done" },
      { label: "Typed message", state: "done" },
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

export const SMART_MCP_CONFIG_EXAMPLE = JSON.stringify(
  {
    mcpServers: {
      "aisana-screen": {
        url: "http://127.0.0.1:<PORT>/mcp",
        headers: {
          Authorization: "Bearer <YOUR_AISANA_TOKEN>",
        },
      },
    },
  },
  null,
  2,
);

export function getSmartSettingsSample(key: string | null): SmartSettingsData | undefined {
  if (!key) return undefined;
  if (key in SMART_SETTINGS_SAMPLES) {
    return SMART_SETTINGS_SAMPLES[key as keyof typeof SMART_SETTINGS_SAMPLES];
  }
  return SMART_SETTINGS_SAMPLES.ready;
}

export function getSmartTaskSamples(lang: string): SmartTaskCardData[] {
  return lang === "en" ? SMART_TASK_SAMPLES_EN : SMART_TASK_SAMPLES;
}
