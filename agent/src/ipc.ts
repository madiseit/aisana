import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import type { AgentStatus, AssistInfo, FaceInfo, IpcCommands, McpInfo, ShowState, TaskCard, TrainEvent, VoiceStatus } from "@aisana/shared";

export { listen };

/** Typed `invoke`: the command names and shapes come from `IpcCommands` (PROTOCOL.md 9). */
export function call<K extends keyof IpcCommands>(cmd: K, args?: Parameters<IpcCommands[K]>[0]): Promise<ReturnType<IpcCommands[K]>> {
  return invoke<ReturnType<IpcCommands[K]>>(cmd, args as Record<string, unknown> | undefined);
}

/** Subscribes to `voice-status`; returns the unsubscribe function. */
export async function onVoiceStatus(fn: (status: VoiceStatus) => void): Promise<() => void> {
  return listen<VoiceStatus>("voice-status", (event) => fn(event.payload));
}

/** Subscribes to `voice-train` (PROTOCOL.md §IPC M47); returns the unsubscribe function. */
export async function onVoiceTrain(fn: (data: TrainEvent) => void): Promise<() => void> {
  return listen<TrainEvent>("voice-train", (event) => fn(event.payload));
}

/** Subscribes to `face` (M48 / T48.4); returns the unsubscribe function. */
export async function onFace(fn: (face: FaceInfo) => void): Promise<() => void> {
  return listen<FaceInfo>("face", (event) => fn(event.payload));
}

export interface VoicePillEvent {
  state: "idle" | "listening" | "loading" | "recognizing" | "thinking" | "confirm" | "done" | "error";
  id?: string;
  source?: "pc" | "phone";
  heard?: string;
  reply?: string;
  confirm?: { text: string; key?: string; args?: Record<string, string>; voice?: boolean };
  replyKey?: string;
  replyArgs?: Record<string, string>;
  /** `dictate`: the pill says `Dictating...` with a microphone; `screen`: `Looking at the screen` with an eye. */
  activity?: "dictate" | "screen";
  /** The chord shown by the idle state, e.g. `Ctrl+Alt+Space`. */
  hotkey?: string;
  level?: number;
}

/** Subscribes to `voice-pill`; returns the unsubscribe function. */
export async function onVoicePill(fn: (data: VoicePillEvent) => void): Promise<() => void> {
  return listen<VoicePillEvent>("voice-pill", (event) => fn(event.payload));
}

/** Subscribes to `voice_draft` (T72.7); returns the unsubscribe function. */
export async function onVoiceDraft(fn: (draft: import("@aisana/shared").VoiceDraft) => void): Promise<() => void> {
  return listen<import("@aisana/shared").VoiceDraft>("voice_draft", (event) => fn(event.payload));
}

/** Subscribes to `aisana://status-changed`; returns the unsubscribe function. */
export async function onStatus(fn: (status: AgentStatus) => void): Promise<() => void> {
  return listen<AgentStatus>("aisana://status-changed", (event) => fn(event.payload));
}

/** Subscribes to `show_state` (M63); returns the unsubscribe function. */
export async function onShowState(fn: (state: ShowState) => void): Promise<() => void> {
  return listen<ShowState>("show_state", (event) => fn(event.payload));
}

/** Subscribes to `task_changed` (PROTOCOL.md 9, T71.3s); returns the unsubscribe function. */
export async function onTaskChanged(fn: (card: TaskCard) => void): Promise<() => void> {
  return listen<TaskCard>("task_changed", (event) => fn(event.payload));
}

/** Subscribes to `assist_changed` (PROTOCOL.md 9, T72.6); returns the unsubscribe function. */
export async function onAssistChanged(fn: (info: AssistInfo) => void): Promise<() => void> {
  return listen<AssistInfo>("assist_changed", (event) => fn(event.payload));
}

/** Subscribes to `mcp_changed` (PROTOCOL.md 11, T73.1); returns the unsubscribe function. */
export async function onMcpChanged(fn: (info: McpInfo) => void): Promise<() => void> {
  return listen<McpInfo>("mcp_changed", (event) => fn(event.payload));
}

/** Asks the window to open a tab (`"actions"`) or a tab with a hint (`"actions:new"`); the tray uses the same event. */
export function navigate(target: string): Promise<void> {
  return emit("aisana://navigate", target);
}

/** Subscribes to `aisana://navigate` (the tray asks the window to open a tab). */
export async function onNavigate(fn: (tab: string) => void): Promise<() => void> {
  return listen<string>("aisana://navigate", (event) => fn(event.payload));
}
