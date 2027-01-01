// T26.4: the "island" of the PC (TASKS.md M26) - one window at the top of the main monitor for the voice assistant and the lyrics.
// The agent decides the mode (a pure state machine in aisana-core) and sends `island_state`; the page only draws it and reports the
// rectangle of its visible panel (`island_rect`) so that the rest of the window lets clicks through.

import type { IslandTimer, TaskCard } from "./ipc";

export type IslandMode = "hidden" | "tab" | "compact" | "expanded" | "orb";

/** T29.5: how the island rests while a song plays (`config.island`). */
export interface IslandSettings {
  restingMode: "bar" | "lyrics";
  /** 6..16. */
  barHeight: number;
  barPosition: "left" | "center" | "right";
}

/** T29.4: the orb of a dictation at the text cursor (`mode: "orb"`); `text` / `key`: the bubble with what went wrong. */
export interface IslandOrbState {
  phase: "listening" | "thinking" | "done" | "error";
  level?: number;
  text?: string | null;
  key?: string | null;
  /** T62.5: `RU -> EN` while a translated dictation runs. */
  label?: string | null;
}

/** The states of the sphere (`ParticlesOrb`). */
export type OrbState = "idle" | "connecting" | "listening" | "thinking" | "speaking";

export type IslandVoicePhase = "idle" | "loading" | "listening" | "recognizing" | "thinking" | "speaking" | "confirm" | "done" | "error";

/** What a button under the shown answer asks the PC to do (`voice_action`); the PC decides what it means. */
export type IslandActionKind = "copy" | "insert" | "speak" | "again" | "memory" | `lang:${string}`;

/** The slow path (vision / 9B model): the estimate and the time so far, in whole seconds. Longer than 2 x etaSec: "A little longer...". */
export interface IslandSlowProgress {
  etaSec: number;
  elapsedSec?: number;
}

/** A hint chip (T26.7): `command` is the same request as if it were said. */
export interface IslandContextChip {
  label: string;
  command: string;
}

/** One option in a button-choice question (PROTOCOL §11, T76.6 / T76.7). */
export interface VoiceChoiceItem {
  /** Raw name as-is (<= 120 chars). */
  text?: string;
  /** i18n key for Aisana's own words (e.g. Morning / Evening). */
  key?: string;
  /** Optional program name (<= 40 chars). */
  note?: string;
}

/** Button-choice prompt attached to PC-local views only (island, Talk, tray). */
export interface VoiceChoices {
  /** One-shot question id (follows T73.10 confirm rules). */
  ask: string;
  /** 2..5 options in the order sent by the PC. */
  items: VoiceChoiceItem[];
}

export interface IslandVoiceState {
  active: boolean;
  phase: IslandVoicePhase;
  /** Microphone level 0..1. */
  level?: number;
  heard?: string;
  reply?: string;
  /** Buttons under the reply: `copy`, `insert`, `speak`, `again`, `lang` (the list of languages). */
  actions?: string[];
  slow?: IslandSlowProgress | null;
  /** T29.2: the Screen help package is being downloaded for this question. */
  download?: { pct: number } | null;
  /** T29.A: the model is being loaded into the memory; the seconds that are probably left. */
  loading?: { etaSec: number } | null;
  chips?: IslandContextChip[];
  confirmId?: string;
  /** A fixed phrase of the agent as an i18n key with its arguments (`voice.reply.*`, `voice.status.*`); `reply` is the fallback text. */
  replyKey?: string;
  replyArgs?: Record<string, string>;
  /** What the confirmation asks (`phase: "confirm"`): free text or an i18n key (`voice.confirm.*`) with its arguments. */
  confirm?: { text: string; key?: string; args?: Record<string, string>; ask?: string; voice?: boolean };  // voice: a spoken word answers it (T75.7)
  /** T76.6 / T76.7: 2..5 button choices for PC-local windows only (never sent to phone). */
  choices?: VoiceChoices;
  /** T28.3: what the phrase was understood as (a command that is being run or was run). */
  understood?: { text: string; key?: string; args?: Record<string, string> };
  /** T28.3: the understood command is being run now. */
  executing?: boolean;
  /** T34.3: `reply` was not pasted over the selection: it is on the clipboard ("check": the program does not show it). */
  pasteHint?: "copied" | "check";
  /** T34.2: something is read aloud; how it can be ended: the word "stop" or Esc, or Esc only. */
  stopHint?: "voice" | "esc";
  /** T53.6: the part of the answer that is being read aloud now; absent when nothing is read or the answer is short. */
  speakingPart?: string;
  /** T43.2: `listening` for a continuation: this long from now; `reply` is the answer before it, still on show. */
  followMs?: number;
  /** T65.7: the fixed phrases of this request are shown in this language (a command said in Kazakh); absent = the interface language. */
  lang?: "kk";
}

export interface IslandLyricsState {
  playing: boolean;
  /** T28.5b: the sung line before the current one; absent up to the first line. */
  prev?: string;
  current?: string;
  next?: string;
  /** T26.F.13: `loading` while the lyrics are being searched for (the island shows three dots), `ready` with lines, `none` when not found or off. */
  status?: "loading" | "ready" | "none";
  /** T26.F.10: milliseconds until the first sung line of a synced song; absent/null once it has started or when the time is unknown. */
  firstLineInMs?: number | null;
}

/** The media buttons of the island (`media_control { kind }`): the same operations as the deck buttons; the PC refuses any other name. */
export type IslandMediaKind = "prev" | "play_pause" | "next" | "mute";

/** The event `island_state` (agent -> window). */
export interface IslandTrack {
  title: string;
  artist?: string;
  art?: string;
  /** T35.7: the length in seconds; null when unknown (a live stream): no track bar. */
  durationSec?: number | null;
  /** The position in seconds at the moment `positionAt` (unix ms). Sent when the track, the playing state or the position
   *  (a seek of more than 3 s) changes: while it plays the page shows `positionSec + (now - positionAt)`. */
  positionSec?: number | null;
  positionAt?: number;
  /** The player lets the position be moved (`island_media_seek`) and the length is known. */
  canSeek?: boolean;
}

export interface IslandEvent {
  mode: IslandMode;
  /** Only in `mode: "orb"`. */
  orb?: IslandOrbState | null;
  /** T29.5: the height and the side of the resting bar (`mode: "tab"`). */
  barHeight?: number;
  barPosition?: "left" | "center" | "right";
  lyrics?: IslandLyricsState | null;
  voice?: IslandVoiceState | null;
  /** T26.F.10 / T35.1b: the track on the PC (title, artist, optional cover data URL); absent when nothing is loaded. */
  track?: IslandTrack;
  /** T35.8: `media.lyrics.pcOverlay`. `off`: `lyrics` carries no lines (only `playing` and `status`; `status: "ready"` =
   *  synced words exist, so the "Text" button is shown). `always`: the words and the player stay on a pause. */
  lyricsMode?: "off" | "auto" | "always";
  /** T26.F.10: a song is playing (with or without a lyrics line). */
  playing?: boolean;
  /** The output of the PC is muted. */
  muted?: boolean;
  /** For previews only: the agent sends the live level in the event `island_level` ({ music, voice }, T32.F). */
  musicLevel?: number;
  /** T30.1: a meeting note is being recorded; the island shows it in every state. */
  recording?: { active: boolean; elapsedSec: number } | null;
  /** T30.2: the programs that use the most memory, with a "Close" button each. */
  memory?: { pid: number; name: string; mb: number }[] | null;
  /** T78.6a: the island is open for a timer (`mode: "expanded"` without `voice`); absent: it is open for something else. */
  timer?: IslandTimer;
  /** T80.5: the card of the smart task that runs; the island shows it instead of `voice`. PC only. */
  smartTask?: TaskCard;
  /** T80.9, with `smartTask`: the mouse is over the line (the page hears nothing where the window lets clicks through). */
  pointer?: boolean;
  /** T80.9: `voice` is the answer of a smart task: it is spoken, and shown by the line, not by a panel of its own. */
  smartSaid?: boolean;
  /** T79.3: the "Text" window is open; its content is `text_tool_get` and the event `aisana://text_tool`. PC only. */
  textTool?: boolean;
}

/** The IPC `island_rect` (window -> agent): the visible panel, in CSS pixels from the top-left corner of the window. */
export interface IslandRect {
  x: number;
  y: number;
  width: number;
  height: number;
}
