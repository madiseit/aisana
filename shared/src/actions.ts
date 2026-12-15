import type { Id, VarName } from "./protocol";

export interface ActionsFile { version: 1; actions: Record<Id, Action>; }

interface ActionBase {
  name: string;          // 1..60 chars, shown in the settings window
  nameRu?: string;       // built-in templates only: the Russian caption of the key on the app strip (DATA_MODEL.md 10.5)
  toggleVar?: VarName;  // after a SUCCESSFUL run the agent inverts this boolean variable (missing = true)
}
export type Action =
  | (ActionBase & { type: "hotkey"; keys: KeyName[] })                 // 1..5 keys
  | (ActionBase & { type: "media"; op: MediaOp })
  | (ActionBase & { type: "launch"; program?: string; aumid?: string; args?: string[]; cwd?: string; hidden?: boolean })  // T62.F: `aumid` (an app of Microsoft Store) instead of `program`
  | (ActionBase & { type: "open_url"; url: string })
  | (ActionBase & { type: "system"; op: SystemOp })
  | (ActionBase & { type: "audio"; op: AudioOp })                                               // M15
  | (ActionBase & { type: "obs"; op: ObsOp; scene?: string; input?: string })                   // M15
  | (ActionBase & { type: "twitch"; op: TwitchOp; message?: string })                           // `message`: the text of an announcement, only there
  | (ActionBase & { type: "youtube"; op: YoutubeOp; message?: string })                         // chat: a message in the chat of the live stream, 1..200 (only with chat); start: go live with the scheduled stream; end: end the live stream
  | (ActionBase & { type: "sequence"; steps: SequenceStep[] })                                  // M15
  | (ActionBase & { type: "screenshot"; area: ShotArea })                                       // M29: to the clipboard and a file
  | (ActionBase & { type: "http"; method: HttpMethod; url: string; body?: string; headers?: Record<string, string> }) // M29: webhook; http:// only to the local network
  | (ActionBase & { type: "notes_record" })                                                     // M30: starts a meeting note or stops the running one
  | (ActionBase & { type: "ha"; entityId: string; service: HaService })                         // M30: Home Assistant
  | (ActionBase & { type: "windows_layout"; windows: WindowSpec[] });                           // M63: puts windows where they were

/** One window of a `windows_layout` (DATA_MODEL.md 21): `rect` = [x, y, w, h] as shares of the work area of the monitor. */
export interface WindowSpec { exe?: string; aumid?: string; monitor: number; rect: [number, number, number, number]; state: "normal" | "maximized"; }

/** `lock`, `sleep`; M17 (DATA_MODEL.md 10.8): the rest. */
export type SystemOp =
  | "lock" | "sleep" | "shutdown" | "restart" | "signout" | "hibernate" | "display_off"
  | "task_manager" | "settings" | "explorer" | "empty_recycle_bin";
export type MediaOp = "play_pause" | "next" | "prev" | "vol_up" | "vol_down" | "mute" | "shuffle" | "repeat"; // shuffle, repeat: M15
export type AudioOp = "mic_toggle" | "out_mute_toggle";
export type ShotArea = "screen" | "window" | "region";
export type HaService = "toggle" | "turn_on" | "turn_off" | "scene";
export type HttpMethod = "GET" | "POST";
export type ObsOp = "record_toggle" | "stream_toggle" | "scene" | "input_mute_toggle" | "save_replay";
export type TwitchOp = "clip" | "announce";
export type YoutubeOp = "chat" | "start" | "end";
export type SequenceStep = { actionId: Id } | { delayMs: number };
export type KeyName = string; // see DATA_MODEL.md 2.2

/** The limits of a `sequence` (DATA_MODEL.md 2.3). */
export const SEQUENCE_LIMITS = { steps: 10, delayMin: 50, delayMax: 10000, delaySum: 15000 } as const;

/** Variables set by the collectors; a user cannot write them (PROTOCOL.md 4, HTTP rules) or toggle them. */
export const RESERVED_VAR_PREFIXES = ["audio.", "mic.", "media.", "obs.", "ai.", "twitch.", "youtube.", "battery.", "mail.", "notes.", "ha."] as const;
export function isReservedVar(name: string): boolean {
  return RESERVED_VAR_PREFIXES.some((p) => name.startsWith(p));
}
